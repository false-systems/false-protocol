//! RFC 8785 with the platform's integer-only number profile.
//!
//! Decode members directly: a JSON map would lose duplicates, and enabling
//! serde_json's raw_value feature would change how other wire types decode.
use std::{borrow::Cow, fmt};

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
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
    let Canonical(bytes) = serde_json::from_slice(&check_numbers(input)?).map_err(invalid)?;
    Ok(bytes)
}

// Inspect number tokens before serde_json can present -0 as a float or,
// with arbitrary_precision enabled by a caller, a decimal as a synthetic map.
// The decoder still checks JSON syntax, including leading zeros and escapes.
fn check_numbers(input: &[u8]) -> Result<Cow<'_, [u8]>, ProtocolError> {
    let mut bytes = Cow::Borrowed(input);
    let mut quoted = false;
    let mut i = 0;
    while i < input.len() {
        match input[i] {
            b'\\' if quoted => i += 1,
            b'"' => quoted = !quoted,
            b'-' | b'0'..=b'9' if !quoted => {
                let start = i;
                while i < input.len() && !b" \t\r\n,]}".contains(&input[i]) {
                    i += 1;
                }
                let token = std::str::from_utf8(&input[start..i]).map_err(invalid)?;
                let number = token.parse::<i64>().map_err(invalid)?;
                if number.unsigned_abs() > (1 << 53) - 1 {
                    return Err(invalid("JSON integer outside safe range"));
                }
                if token == "-0" {
                    bytes.to_mut()[start] = b' ';
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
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
    let mut object = value
        .as_object()
        .ok_or_else(|| invalid("digest target must be a JSON object"))?
        .clone();
    object.remove(field);
    sha256(&Value::Object(object))
}

fn hash(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

struct Canonical(Vec<u8>);

impl<'de> Deserialize<'de> for Canonical {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_any(Encoder)
    }
}

struct Encoder;

impl<'de> Visitor<'de> for Encoder {
    type Value = Canonical;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON with only safe integer numbers")
    }

    fn visit_unit<E: Error>(self) -> Result<Canonical, E> {
        Ok(Canonical(b"null".to_vec()))
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Canonical, E> {
        Ok(Canonical(value.to_string().into_bytes()))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Canonical, E> {
        serde_json::to_vec(value).map(Canonical).map_err(E::custom)
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Canonical, E> {
        Ok(Canonical(value.to_string().into_bytes()))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Canonical, E> {
        self.visit_i64(value.try_into().map_err(E::custom)?)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Canonical, A::Error> {
        let mut bytes = vec![b'['];
        while let Some(Canonical(element)) = seq.next_element()? {
            if bytes.len() > 1 {
                bytes.push(b',');
            }
            bytes.extend(element);
        }
        bytes.push(b']');
        Ok(Canonical(bytes))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Canonical, A::Error> {
        let mut members = Vec::new();
        while let Some(member) = map.next_entry::<String, Canonical>()? {
            members.push(member);
        }
        members.sort_unstable_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
        if members.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err(A::Error::custom("duplicate JSON object key"));
        }
        let mut bytes = vec![b'{'];
        for (i, (key, Canonical(value))) in members.into_iter().enumerate() {
            if i != 0 {
                bytes.push(b',');
            }
            serde_json::to_writer(&mut bytes, &key).map_err(A::Error::custom)?;
            bytes.push(b':');
            bytes.extend(value);
        }
        bytes.push(b'}');
        Ok(Canonical(bytes))
    }
}
