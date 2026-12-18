use serde::{Deserialize, Serialize};

/// Structured error information (FALSE Protocol Error block).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OccurrenceError {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    pub what_failed: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why_it_matters: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub possible_causes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_fix: Option<String>,
}

/// Exact confidence on the wire: 10,000 basis points = 100%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16")]
pub struct ConfidenceBps(u16);

impl TryFrom<u16> for ConfidenceBps {
    type Error = &'static str;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        if value > 10_000 {
            return Err("confidence exceeds 10000 basis points");
        }
        Ok(Self(value))
    }
}

impl From<ConfidenceBps> for u16 {
    fn from(score: ConfidenceBps) -> Self {
        score.0
    }
}

/// Analysis information (FALSE Protocol Reasoning block).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OccurrenceReasoning {
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
    pub confidence_bps: ConfidenceBps,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub steps: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_cause: Option<CauseRef>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub causal_chain: Vec<CauseRef>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub patterns_matched: Vec<PatternMatch>,

    /// Alternative causal explanations that were considered.
    /// Present only when multiple plausible causes exist.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub alternative_explanations: Vec<CauseRef>,
}

/// Reference to a causal occurrence.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CauseRef {
    pub occurrence_id: String,
    #[serde(rename = "type")]
    pub cause_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence_bps: Option<ConfidenceBps>,
}

/// Record of a matched causality pattern.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternMatch {
    pub pattern_id: String,
    pub name: String,
    pub confidence_bps: ConfidenceBps,
}

/// Lifecycle history (FALSE Protocol History block).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OccurrenceHistory {
    pub steps: Vec<HistoryStep>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryStep {
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confidence_is_bounded_in_builders_and_on_the_wire() {
        for value in [0, 10_000] {
            assert_eq!(u16::from(ConfidenceBps::try_from(value).unwrap()), value);
        }
        assert!(ConfidenceBps::try_from(10_001).is_err());
        assert!(serde_json::from_str::<ConfidenceBps>("10001").is_err());
        assert!(serde_json::from_str::<ConfidenceBps>("0.87").is_err());
    }

    #[test]
    fn occurrence_error_default() {
        let err = OccurrenceError::default();
        assert_eq!(err.code, "");
        assert_eq!(err.what_failed, "");
        assert!(err.possible_causes.is_empty());
    }

    #[test]
    fn reasoning_with_alternative_explanations() {
        let reasoning = OccurrenceReasoning {
            summary: "OOM kill caused pod restart".into(),
            explanation: None,
            confidence_bps: 8700.try_into().unwrap(),
            steps: Vec::new(),
            root_cause: None,
            causal_chain: Vec::new(),
            patterns_matched: Vec::new(),
            alternative_explanations: vec![CauseRef {
                occurrence_id: "01ARZ3NDEKTSV4RRFFQ69G5FAV".into(),
                cause_type: "deployment.update".into(),
                summary: Some("Recent deployment to auth service".into()),
                confidence_bps: Some(2300.try_into().unwrap()),
            }],
        };
        let json = serde_json::to_string(&reasoning).unwrap();
        assert!(json.contains("\"alternative_explanations\""));
        let wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(wire["confidence_bps"], 8700);
        assert_eq!(wire["alternative_explanations"][0]["confidence_bps"], 2300);
        let back: OccurrenceReasoning = serde_json::from_str(&json).unwrap();
        assert_eq!(back.alternative_explanations.len(), 1);
        assert_eq!(
            back.alternative_explanations[0].cause_type,
            "deployment.update"
        );
    }

    #[test]
    fn reasoning_skips_empty_alternative_explanations() {
        let reasoning = OccurrenceReasoning {
            summary: "test".into(),
            explanation: None,
            confidence_bps: 5000.try_into().unwrap(),
            steps: Vec::new(),
            root_cause: None,
            causal_chain: Vec::new(),
            patterns_matched: Vec::new(),
            alternative_explanations: Vec::new(),
        };
        let json = serde_json::to_string(&reasoning).unwrap();
        assert!(!json.contains("\"alternative_explanations\""));
    }
}
