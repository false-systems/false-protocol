//! Choose the encoding explicitly: `jcs` for new contracts, `v1` for existing ones.
pub mod jcs;
pub mod v1;

use crate::error::{ErrorCode, ProtocolError};
use serde_json::{Map, Value};

/// The fields a gate receipt's digest covers.
///
/// An allowlist, deliberately — not "the receipt minus `id` and
/// `receipt_digest`". A denylist silently folds in any field a producer later
/// adds, and that is not hypothetical: when a producer attached a verifier's
/// envelope to receipts, every consumer recomputing by exclusion started disagreeing
/// with the producer and receipt import broke across the stack. Both suites
/// stayed green, because each side was correct about its own definition; the
/// defect lived in the agreement between them.
///
/// Adding a field here changes every future receipt's digest and id, so it is
/// a breaking change. Adding a field to a receipt *outside* this list is not.
pub const GATE_RECEIPT_CONTENT_FIELDS: &[&str] = &[
    "gate",
    "gate_spec_digest",
    "subject",
    "started_at",
    "finished_at",
    "duration_ms",
    "exit_code",
    "stdout",
    "stderr",
    "environment",
    "evidence_grade",
];

/// Compute a gate receipt's digest from its JSON form.
///
/// Projects the receipt onto [`GATE_RECEIPT_CONTENT_FIELDS`] and digests that,
/// so a producer and a consumer cannot drift apart over which fields count.
/// Refuses a receipt missing any of them rather than digesting a partial
/// projection, which would silently produce a plausible wrong answer.
pub fn gate_receipt_digest(receipt: &Value) -> Result<String, ProtocolError> {
    let object = receipt.as_object().ok_or_else(|| {
        ProtocolError::new(
            ErrorCode::InvalidRequest,
            "gate receipt must be a JSON object",
            false,
            "false-protocol",
        )
    })?;
    let mut content = Map::new();
    for field in GATE_RECEIPT_CONTENT_FIELDS {
        let value = object.get(*field).ok_or_else(|| {
            ProtocolError::new(
                ErrorCode::InvalidRequest,
                format!("gate receipt is missing the `{field}` field its digest covers"),
                false,
                "false-protocol",
            )
        })?;
        content.insert((*field).to_string(), value.clone());
    }
    v1::sha256(&Value::Object(content))
}

/// The receipt id derived from a receipt digest.
pub fn gate_receipt_id(digest: &str) -> String {
    format!(
        "gatercpt_{}",
        digest.strip_prefix("sha256:").unwrap_or(digest)
    )
}

#[cfg(test)]
mod tests {
    use super::jcs::{canonical_json, canonical_json_from_slice, sha256, sha256_without};
    use serde_json::json;

    use super::*;

    #[test]
    fn raw_input_is_checked_before_map_or_number_conversion() {
        for raw in [
            r#"{"a":1,"a":2}"#,
            r#"[{"nested":{"a":1,"\u0061":null}}]"#,
            r#"{"x":1e0}"#,
            "-0.0",
            "-0e0",
            "[-0, -0.0]",
            "-00",
            "1e-0",
            "0e0",
            "1.0",
            "9007199254740992",
            "-9007199254740992",
            "18446744073709551616",
            "1844674407370955161618446744073709551616",
            "null true",
            r#""\uD800""#,
        ] {
            assert!(canonical_json_from_slice(raw.as_bytes()).is_err(), "{raw}");
            assert!(jcs::sha256_from_slice(raw.as_bytes()).is_err(), "{raw}");
        }
        let input = br#" { "b": [ -0, null, "\u000F\/\b\n" ], "a": true } "#;
        let output = br#"{"a":true,"b":[0,null,"\u000f/\b\n"]}"#;
        assert_eq!(canonical_json_from_slice(input).unwrap(), output);
        assert_eq!(canonical_json_from_slice(output).unwrap(), output);
        // Independent reference encoder, including integer -0 and escaped control characters.
        assert_eq!(
            jcs::sha256_from_slice(input).unwrap(),
            "sha256:4020141b34d827912500c2b67d60e0293a3f5ade1a73cef960658698585ac13b"
        );
    }

    #[test]
    fn numeric_looking_objects_are_not_number_tokens() {
        let object = br#"{"$serde_json::private::Number":"1.5"}"#;
        assert_eq!(canonical_json_from_slice(object).unwrap(), object);
        assert!(canonical_json_from_slice(b"1.5").is_err());
    }

    #[test]
    fn integer_negative_zero_is_not_a_decimal_or_part_of_a_string() {
        let input = br#"{"-0":[-0," -0 ","\"-0",{"zero":-0}]}"#;
        let expected = br#"{"-0":[0," -0 ","\"-0",{"zero":0}]}"#;
        assert_eq!(canonical_json_from_slice(input).unwrap(), expected);
    }

    #[test]
    fn utf16_order_is_recursive_even_inside_arrays() {
        let value = json!({"\u{e000}":true, "\u{10000}": [2, {"\u{e000}":1, "\u{10000}":null}]});
        let expected = "{\"\u{10000}\":[2,{\"\u{10000}\":null,\"\u{e000}\":1}],\"\u{e000}\":true}";
        assert_eq!(canonical_json(&value).unwrap(), expected.as_bytes());
        let mut signed = value.clone();
        signed["signature"] = json!("not covered");
        assert_eq!(
            sha256_without(&signed, "signature").unwrap(),
            sha256(&value).unwrap()
        );
    }

    #[test]
    fn only_safe_integers_are_admitted() {
        for bad in [
            json!(9007199254740992_u64),
            json!(-9007199254740992_i64),
            json!(1.5),
        ] {
            let input = json!({"a": [bad]});
            assert!(canonical_json(&input).is_err());
            assert!(sha256(&input).is_err());
            assert!(sha256_without(&input, "other").is_err());
        }
        let good = json!([-9007199254740991_i64, 9007199254740991_u64, null]);
        assert_eq!(
            canonical_json(&good).unwrap(),
            b"[-9007199254740991,9007199254740991,null]"
        );
        assert_ne!(
            sha256(&json!({"x":null})).unwrap(),
            sha256(&json!({})).unwrap()
        );
    }

    #[test]
    fn object_order_does_not_change_digest() {
        assert_eq!(
            sha256(&json!({"a": 1, "b": {"c": 2}})).unwrap(),
            sha256(&json!({"b": {"c": 2}, "a": 1})).unwrap()
        );
    }
}

#[cfg(test)]
mod gate_receipt_tests {
    use super::*;
    use serde_json::json;

    fn receipt() -> Value {
        json!({
            "id": "gatercpt_ignored",
            "receipt_digest": "sha256:ignored",
            "gate": "rust-format",
            "gate_spec_digest": "sha256:spec",
            "subject": {"tree_oid": "abc"},
            "started_at": "2026-08-16T00:00:00Z",
            "finished_at": "2026-08-16T00:00:01Z",
            "duration_ms": 1000,
            "exit_code": 0,
            "stdout": {"digest": "sha256:out"},
            "stderr": {"digest": "sha256:err"},
            "environment": {"operating_system": "macos"},
            "evidence_grade": "isolated_snapshot"
        })
    }

    #[test]
    fn receipt_round_trip_preserves_ordinary_json_keys() {
        let mut original = receipt();
        original["environment"] = json!({"$serde_json::private::RawValue": "null"});
        let bytes = serde_json::to_vec(&original).unwrap();
        let decoded: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(decoded["environment"], original["environment"]);
        assert_eq!(
            gate_receipt_digest(&decoded).unwrap(),
            gate_receipt_digest(&original).unwrap()
        );
    }

    #[test]
    fn gate_receipt_v1_golden_ids() {
        // The second vector distinguishes the original byte order and number
        // domain from the integer-only UTF-16 profile.
        let mut extended = receipt();
        extended["environment"] = json!({
            "\u{10000}": [null, 1.5],
            "\u{e000}": 9_007_199_254_740_992_u64,
        });
        for (value, hash) in [
            (
                receipt(),
                "bc3908c9e4aa6bfff40b4c0900d35ab67d6715806e4202687b52eccdcfcb16ae",
            ),
            (
                extended,
                "3eba20ffbda6773d56cabc43ea6d78dee6494bcfa62fb60844654593a051ad93",
            ),
        ] {
            let digest = gate_receipt_digest(&value).unwrap();
            assert_eq!(digest, format!("sha256:{hash}"));
            assert_eq!(gate_receipt_id(&digest), format!("gatercpt_{hash}"));
        }
    }

    #[test]
    fn a_field_outside_the_content_list_does_not_change_the_digest() {
        // The incident this exists to prevent: a producer attached a
        // verifier's envelope, and every consumer recomputing by exclusion
        // disagreed.
        let bare = gate_receipt_digest(&receipt()).unwrap();
        let mut sealed = receipt();
        sealed["verifier"] = json!({"envelope": "verifier-envelope.v1", "digest": "sha256:x"});
        sealed["some_future_field"] = json!(42);
        assert_eq!(gate_receipt_digest(&sealed).unwrap(), bare);
    }

    #[test]
    fn id_and_receipt_digest_are_never_part_of_it() {
        let bare = gate_receipt_digest(&receipt()).unwrap();
        let mut relabelled = receipt();
        relabelled["id"] = json!("gatercpt_something_else");
        relabelled["receipt_digest"] = json!("sha256:something_else");
        assert_eq!(gate_receipt_digest(&relabelled).unwrap(), bare);
    }

    #[test]
    fn changing_a_covered_field_changes_the_digest() {
        let bare = gate_receipt_digest(&receipt()).unwrap();
        let mut altered = receipt();
        altered["exit_code"] = json!(1);
        assert_ne!(gate_receipt_digest(&altered).unwrap(), bare);
    }

    #[test]
    fn a_missing_covered_field_is_refused_not_digested() {
        // Digesting a partial projection would produce a plausible wrong
        // answer, which is worse than refusing.
        let mut partial = receipt();
        partial.as_object_mut().unwrap().remove("environment");
        let error = gate_receipt_digest(&partial).unwrap_err();
        assert!(format!("{error}").contains("environment"), "{error}");
    }

    #[test]
    fn key_order_in_the_input_does_not_matter() {
        let forward = gate_receipt_digest(&receipt()).unwrap();
        let reordered: Value = serde_json::from_str(&serde_json::to_string(&receipt()).unwrap())
            .map(|value: Value| {
                let object = value.as_object().unwrap().clone();
                let mut reversed = Map::new();
                for (key, value) in object.into_iter().rev() {
                    reversed.insert(key, value);
                }
                Value::Object(reversed)
            })
            .unwrap();
        assert_eq!(gate_receipt_digest(&reordered).unwrap(), forward);
    }

    #[test]
    fn the_id_is_derived_from_the_digest() {
        let digest = gate_receipt_digest(&receipt()).unwrap();
        let id = gate_receipt_id(&digest);
        assert_eq!(id, format!("gatercpt_{}", &digest[7..]));
        assert!(id.starts_with("gatercpt_"));
    }

    #[test]
    fn a_non_object_receipt_is_refused() {
        assert!(gate_receipt_digest(&json!([1, 2, 3])).is_err());
    }
}
