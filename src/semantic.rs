use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    ActionRef, CompletionWitnessRef, EvidenceRef, GateReceiptRef, GateRef, ObligationRef,
    RepositoryPointRef, RepositoryRef, SpecRef, ToolCallRef, WorkRef, WorkerRunRef,
};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SemanticError {
    #[error("invalid typed reference: expected prefix `{expected_prefix}`, observed `{observed}`")]
    InvalidId {
        expected_prefix: &'static str,
        observed: String,
    },
    #[error(
        "unsupported protocol major version {observed}; this build supports major {supported}"
    )]
    UnsupportedMajor { supported: u16, observed: u16 },
    #[error("invalid semantic fact: {subject} {relation:?} {object}")]
    InvalidFact {
        subject: &'static str,
        relation: Relation,
        object: &'static str,
    },
    #[error("digest mismatch: expected `{expected}`, observed `{observed}`")]
    DigestMismatch { expected: String, observed: String },
    #[error("invalid protocol payload: {0}")]
    InvalidPayload(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProtocolVersion {
    pub major: u16,
    pub minor: u16,
}

impl ProtocolVersion {
    pub const V1: Self = Self { major: 1, minor: 0 };

    pub fn validate(self) -> Result<(), SemanticError> {
        if self.major != Self::V1.major {
            return Err(SemanticError::UnsupportedMajor {
                supported: Self::V1.major,
                observed: self.major,
            });
        }
        Ok(())
    }
}

impl Default for ProtocolVersion {
    fn default() -> Self {
        Self::V1
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum EntityRef {
    Spec(SpecRef),
    Work(WorkRef),
    Obligation(ObligationRef),
    Gate(GateRef),
    GateReceipt(GateReceiptRef),
    Repository(RepositoryRef),
    RepositoryPoint(RepositoryPointRef),
    WorkerRun(WorkerRunRef),
    Action(ActionRef),
    ToolCall(ToolCallRef),
    Evidence(EvidenceRef),
    CompletionWitness(CompletionWitnessRef),
}

impl EntityRef {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Spec(_) => "spec",
            Self::Work(_) => "work",
            Self::Obligation(_) => "obligation",
            Self::Gate(_) => "gate",
            Self::GateReceipt(_) => "gate_receipt",
            Self::Repository(_) => "repository",
            Self::RepositoryPoint(_) => "repository_point",
            Self::WorkerRun(_) => "worker_run",
            Self::Action(_) => "action",
            Self::ToolCall(_) => "tool_call",
            Self::Evidence(_) => "evidence",
            Self::CompletionWitness(_) => "completion_witness",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    Implements,
    BoundTo,
    Requires,
    Executes,
    ContainsAction,
    CausedBy,
    TransformsFrom,
    TransformsTo,
    Verifies,
    Supports,
    Invalidates,
    Closes,
    SealedBy,
}

/// A product's own name, as it self-declares. The protocol defines the *shape*
/// of a fact — not which products exist or what each may assert. A product
/// names itself, and its authority grammar lives in its own repository.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Product(String);

impl TryFrom<String> for Product {
    type Error = SemanticError;

    fn try_from(id: String) -> Result<Self, Self::Error> {
        Self::new(id)
    }
}

impl Product {
    pub fn new(id: impl Into<String>) -> Result<Self, SemanticError> {
        let id = id.into();
        if id.trim().is_empty()
            || id.contains(char::is_control)
            || id.contains(['\u{2028}', '\u{2029}'])
        {
            return Err(SemanticError::InvalidPayload(
                "product name must be nonempty and fit one line".into(),
            ));
        }
        Ok(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Product {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct FactSource {
    pub product: Product,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_entity: Option<EntityRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_sequence: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemanticFact {
    pub subject: EntityRef,
    pub relation: Relation,
    pub object: EntityRef,
    pub source: FactSource,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<EvidenceRef>,
}

pub fn validate_fact(fact: &SemanticFact) -> Result<(), SemanticError> {
    use EntityRef::*;
    use Relation::*;

    let valid = matches!(
        (&fact.subject, fact.relation, &fact.object),
        (Work(_), Implements, Spec(_))
            | (Work(_), BoundTo, RepositoryPoint(_))
            | (WorkerRun(_), BoundTo, RepositoryPoint(_))
            | (GateReceipt(_), BoundTo, RepositoryPoint(_))
            | (Work(_), Requires, Obligation(_))
            | (Work(_), Requires, Gate(_))
            | (WorkerRun(_), Executes, Work(_))
            | (WorkerRun(_), ContainsAction, Action(_))
            | (Action(_), CausedBy, ToolCall(_))
            | (Action(_), TransformsFrom, RepositoryPoint(_))
            | (WorkerRun(_), TransformsFrom, RepositoryPoint(_))
            | (Action(_), TransformsTo, RepositoryPoint(_))
            | (WorkerRun(_), TransformsTo, RepositoryPoint(_))
            | (GateReceipt(_), Verifies, RepositoryPoint(_))
            | (GateReceipt(_), Supports, Obligation(_))
            | (Evidence(_), Supports, Obligation(_))
            | (Evidence(_), Supports, CompletionWitness(_))
            | (RepositoryPoint(_), Invalidates, GateReceipt(_))
            | (CompletionWitness(_), Closes, Work(_))
            | (Evidence(_), SealedBy, Evidence(_))
            | (CompletionWitness(_), SealedBy, Evidence(_))
    );
    if valid {
        Ok(())
    } else {
        Err(SemanticError::InvalidFact {
            subject: fact.subject.kind(),
            relation: fact.relation,
            object: fact.object.kind(),
        })
    }
}

/// Projections with self-declared product names cannot be decoded by v1 readers.
/// Keep their format independent of work/worker negotiation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProjectionFormat {
    #[serde(rename = "semantic-projection.v2")]
    V2,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SemanticProjection {
    pub protocol: ProjectionFormat,
    pub entities: Vec<EntityRef>,
    pub facts: Vec<SemanticFact>,
}

impl SemanticProjection {
    pub fn derive(facts: impl IntoIterator<Item = SemanticFact>) -> Result<Self, SemanticError> {
        let mut entities = BTreeSet::new();
        let mut unique = BTreeSet::new();
        for fact in facts {
            validate_fact(&fact)?;
            entities.insert(fact.subject.clone());
            entities.insert(fact.object.clone());
            entities.extend(fact.evidence.iter().cloned().map(EntityRef::Evidence));
            unique.insert(fact);
        }
        Ok(Self {
            protocol: ProjectionFormat::V2,
            entities: entities.into_iter().collect(),
            facts: unique.into_iter().collect(),
        })
    }

    pub fn render(&self) -> String {
        self.facts
            .iter()
            .map(|fact| {
                format!(
                    "{} {:?} {} [{}]",
                    display_ref(&fact.subject),
                    fact.relation,
                    display_ref(&fact.object),
                    fact.source.product.as_str()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn display_ref(entity: &EntityRef) -> &str {
    match entity {
        EntityRef::Spec(value) => value.as_str(),
        EntityRef::Work(value) => value.as_str(),
        EntityRef::Obligation(value) => value.as_str(),
        EntityRef::Gate(value) => value.as_str(),
        EntityRef::GateReceipt(value) => value.as_str(),
        EntityRef::Repository(value) => value.as_str(),
        EntityRef::RepositoryPoint(value) => value.as_str(),
        EntityRef::WorkerRun(value) => value.as_str(),
        EntityRef::Action(value) => value.as_str(),
        EntityRef::ToolCall(value) => value.as_str(),
        EntityRef::Evidence(value) => value.as_str(),
        EntityRef::CompletionWitness(value) => value.as_str(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> FactSource {
        FactSource {
            product: Product::new("example").unwrap(),
            source_entity: None,
            event_sequence: None,
        }
    }

    fn fact(subject: EntityRef, relation: Relation, object: EntityRef) -> SemanticFact {
        SemanticFact {
            subject,
            relation,
            object,
            source: source(),
            evidence: Vec::new(),
        }
    }

    #[test]
    fn required_allowed_shapes_validate() {
        let work = EntityRef::Work("work_01".parse().unwrap());
        let spec = EntityRef::Spec("spec_01".parse().unwrap());
        let run = EntityRef::WorkerRun("run_01".parse().unwrap());
        let point = EntityRef::RepositoryPoint("rpoint_01".parse().unwrap());
        assert!(validate_fact(&fact(work.clone(), Relation::Implements, spec)).is_ok());
        assert!(validate_fact(&fact(run, Relation::Executes, work.clone())).is_ok());
        assert!(validate_fact(&fact(work, Relation::BoundTo, point)).is_ok());
    }

    #[test]
    fn forbidden_shapes_fail() {
        let run = EntityRef::WorkerRun("run_01".parse().unwrap());
        let spec = EntityRef::Spec("spec_01".parse().unwrap());
        assert!(validate_fact(&fact(run, Relation::Implements, spec)).is_err());

        let point = EntityRef::RepositoryPoint("rpoint_01".parse().unwrap());
        let work = EntityRef::Work("work_01".parse().unwrap());
        assert!(validate_fact(&fact(point, Relation::Closes, work)).is_err());
    }

    #[test]
    fn projection_is_sorted_and_deduplicated() {
        let item = fact(
            EntityRef::Work("work_01".parse().unwrap()),
            Relation::Implements,
            EntityRef::Spec("spec_01".parse().unwrap()),
        );
        let projection = SemanticProjection::derive([item.clone(), item]).unwrap();
        assert_eq!(projection.facts.len(), 1);
        assert_eq!(projection.entities.len(), 2);
    }

    #[test]
    fn any_self_declared_product_validates_by_shape() {
        // Authority is a product's own concern, not the protocol's: any product
        // may name itself, and a fact is judged by its shape (validate_fact),
        // not by a hard-coded product grammar.
        let mut item = fact(
            EntityRef::WorkerRun("run_01".parse().unwrap()),
            Relation::Executes,
            EntityRef::Work("work_01".parse().unwrap()),
        );
        item.source.product = Product::new("example").unwrap();
        assert!(SemanticProjection::derive([item]).is_ok());
    }

    #[test]
    fn projection_format_is_distinct_from_the_v1_worker_protocol() {
        let projection = SemanticProjection::derive([fact(
            EntityRef::WorkerRun("run_01".parse().unwrap()),
            Relation::Executes,
            EntityRef::Work("work_01".parse().unwrap()),
        )])
        .unwrap();
        let mut wire = serde_json::to_value(&projection).unwrap();
        assert_eq!(wire["protocol"], "semantic-projection.v2");
        assert_eq!(
            serde_json::from_value::<SemanticProjection>(wire.clone()).unwrap(),
            projection
        );
        wire["protocol"] = serde_json::json!({"major":1, "minor":0});
        assert!(serde_json::from_value::<SemanticProjection>(wire).is_err());
    }

    #[test]
    fn product_names_must_fit_one_display_row() {
        for name in [" ", "first\nsecond", "a\rb"] {
            assert!(Product::new(name).is_err());
            assert!(serde_json::from_value::<Product>(serde_json::json!(name)).is_err());
        }
    }

    #[test]
    fn unsupported_major_fails_but_newer_minor_is_additive() {
        assert!(ProtocolVersion { major: 1, minor: 9 }.validate().is_ok());
        assert!(ProtocolVersion { major: 2, minor: 0 }.validate().is_err());
    }
}
