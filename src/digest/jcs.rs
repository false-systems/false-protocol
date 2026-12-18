//! RFC 8785 with the platform's integer-only number profile.
//!
//! Read wire input before constructing a JSON map. Borrow raw members so we
//! can distinguish the integer -0 from decimal -0.0, and compare decoded keys
//! before any map can overwrite duplicates.
use std::fmt;

use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::{ErrorCode, ProtocolError};

fn invalid(error: impl fmt::Display) -> ProtocolError {
    ProtocolError::new(
        ErrorCode::InvalidRequest,
        error.to_string(),
        false,
        "false-protocol",
    )
}

/// Canonicalize JSON on the wire, rejecting duplicate names at every depth.
pub fn canonical_json_from_slice(input: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    let raw = serde_json::from_slice(input).map_err(invalid)?;
    let mut bytes = Vec::new();
    write_value(raw, &mut bytes, 0)?;
    Ok(bytes)
}

/// For values created as JSON. Use `canonical_json_from_slice` on received
/// bytes: a map cannot recover duplicate names, and a generic serializer
/// may already have converted non-finite floats into null.
pub fn canonical_json(value: &Value) -> Result<Vec<u8>, ProtocolError> {
    canonical_json_from_slice(&serde_json::to_vec(value).map_err(invalid)?)
}

pub fn sha256_from_slice(input: &[u8]) -> Result<String, ProtocolError> {
    Ok(hash(&canonical_json_from_slice(input)?))
}

pub fn sha256(value: &Value) -> Result<String, ProtocolError> {
    Ok(hash(&canonical_json(value)?))
}

pub fn sha256_without(value: &Value, field: &str) -> Result<String, ProtocolError> {
    let json = serde_json::to_vec(value).map_err(invalid)?;
    let mut members = object(&json)?;
    members.retain(|(key, _)| key != field);
    let mut bytes = Vec::new();
    write_object(members, &mut bytes, 0)?;
    Ok(hash(&bytes))
}

fn hash(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

type Members<'a> = Vec<(String, &'a RawValue)>;

fn object(input: &[u8]) -> Result<Members<'_>, ProtocolError> {
    struct Object;
    impl<'de> Visitor<'de> for Object {
        type Value = Members<'de>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a JSON object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut members = Vec::new();
            while let Some(member) = map.next_entry::<String, &RawValue>()? {
                members.push(member);
            }
            Ok(members)
        }
    }

    let mut decoder = serde_json::Deserializer::from_slice(input);
    let mut members = decoder.deserialize_map(Object).map_err(invalid)?;
    decoder.end().map_err(invalid)?;
    members.sort_unstable_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
    if members.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(invalid("duplicate JSON object key"));
    }
    Ok(members)
}

fn write_object(
    members: Members<'_>,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), ProtocolError> {
    out.push(b'{');
    for (i, (key, value)) in members.into_iter().enumerate() {
        if i != 0 {
            out.push(b',');
        }
        serde_json::to_writer(&mut *out, &key).map_err(invalid)?;
        out.push(b':');
        write_value(value, out, depth + 1)?;
    }
    out.push(b'}');
    Ok(())
}

fn write_value(raw: &RawValue, out: &mut Vec<u8>, depth: usize) -> Result<(), ProtocolError> {
    // Each raw member starts a new decoder. Keep one nesting limit across them.
    if depth >= 128 {
        return Err(invalid("JSON nesting limit exceeded"));
    }
    let text = raw.get();
    match text.as_bytes()[0] {
        b'{' => write_object(object(text.as_bytes())?, out, depth)?,
        b'[' => {
            let elements: Vec<&RawValue> = serde_json::from_str(text).map_err(invalid)?;
            out.push(b'[');
            for (i, element) in elements.into_iter().enumerate() {
                if i != 0 {
                    out.push(b',');
                }
                write_value(element, out, depth + 1)?;
            }
            out.push(b']');
        }
        b'"' => {
            let decoded: String = serde_json::from_str(text).map_err(invalid)?;
            serde_json::to_writer(out, &decoded).map_err(invalid)?;
        }
        b'n' | b't' | b'f' => out.extend_from_slice(text.as_bytes()),
        _ => {
            let number = text
                .parse::<i64>()
                .map_err(|_| invalid("expected a safe JSON integer"))?;
            if number.unsigned_abs() > (1 << 53) - 1 {
                return Err(invalid("JSON integer outside safe range"));
            }
            serde_json::to_writer(out, &number).map_err(invalid)?;
        }
    }
    Ok(())
}
