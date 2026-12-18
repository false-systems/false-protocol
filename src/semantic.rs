use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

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

/// An opaque identity inside a domain's vocabulary. The namespace can carry
/// the vocabulary version. IDs are local to the (namespace, kind) pair.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(deny_unknown_fields)]
pub struct EntityRef {
    #[serde(deserialize_with = "read_name")]
    pub namespace: String,
    #[serde(deserialize_with = "read_name")]
    pub kind: String,
    #[serde(deserialize_with = "read_id")]
    pub id: String,
}

impl EntityRef {
    pub fn new(
        namespace: impl Into<String>,
        kind: impl Into<String>,
        id: impl Into<String>,
    ) -> Result<Self, SemanticError> {
        let entity = Self {
            namespace: namespace.into(),
            kind: kind.into(),
            id: id.into(),
        };
        entity.validate()?;
        Ok(entity)
    }

    fn validate(&self) -> Result<(), SemanticError> {
        validate_name(&self.namespace)?;
        validate_name(&self.kind)?;
        validate_local_id(&self.id)
    }
}

impl std::fmt::Display for EntityRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}:{}", self.namespace, self.kind, self.id)
    }
}

/// A predicate name, not a declaration of its meaning or allowed endpoints.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(deny_unknown_fields)]
pub struct Relation {
    #[serde(deserialize_with = "read_name")]
    pub namespace: String,
    #[serde(deserialize_with = "read_name")]
    pub name: String,
}

impl Relation {
    pub fn new(
        namespace: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<Self, SemanticError> {
        let relation = Self {
            namespace: namespace.into(),
            name: name.into(),
        };
        relation.validate()?;
        Ok(relation)
    }

    fn validate(&self) -> Result<(), SemanticError> {
        validate_name(&self.namespace)?;
        validate_name(&self.name)
    }
}

impl std::fmt::Display for Relation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.namespace, self.name)
    }
}

fn validate_name(value: &str) -> Result<(), SemanticError> {
    if !value.split('.').all(|part| {
        let mut bytes = part.bytes();
        bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
            && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    }) {
        return Err(SemanticError::InvalidPayload(
            "invalid namespace, kind or relation name".into(),
        ));
    }
    Ok(())
}

fn validate_local_id(value: &str) -> Result<(), SemanticError> {
    if value.is_empty() || value.contains(char::is_whitespace) || value.contains(char::is_control) {
        return Err(SemanticError::InvalidPayload(
            "expected a nonempty ID without whitespace or controls".into(),
        ));
    }
    Ok(())
}

fn read_name<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<String, D::Error> {
    let name = String::deserialize(decoder)?;
    validate_name(&name).map_err(serde::de::Error::custom)?;
    Ok(name)
}

fn read_id<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<String, D::Error> {
    let id = String::deserialize(decoder)?;
    validate_local_id(&id).map_err(serde::de::Error::custom)?;
    Ok(id)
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
#[serde(deny_unknown_fields)]
pub struct FactSource {
    pub product: Product,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_entity: Option<EntityRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_sequence: Option<u64>,
}

impl FactSource {
    pub(crate) fn validate(&self) -> Result<(), SemanticError> {
        if let Some(source) = &self.source_entity {
            source.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct SemanticFact {
    pub subject: EntityRef,
    pub relation: Relation,
    pub object: EntityRef,
    pub source: FactSource,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<EntityRef>,
}

/// Check syntax only. A source must name a product (enforced by `Product`).
/// The dictionary owns direction and meaning. Products check authority and
/// whether the supplied evidence suffices.
pub fn validate_fact(fact: &SemanticFact) -> Result<(), SemanticError> {
    fact.subject.validate()?;
    fact.relation.validate()?;
    fact.object.validate()?;
    fact.source.validate()?;
    for evidence in &fact.evidence {
        evidence.validate()?;
    }
    Ok(())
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
            entities.extend(fact.source.source_entity.iter().cloned());
            entities.extend(fact.evidence.iter().cloned());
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
                    "{} {} {} [{}]",
                    fact.subject, fact.relation, fact.object, fact.source.product
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact() -> SemanticFact {
        SemanticFact {
            subject: EntityRef::new("one.v1", "item", "a").unwrap(),
            relation: Relation::new("one.v1", "points_to").unwrap(),
            object: EntityRef::new("two.v1", "item", "a").unwrap(),
            source: FactSource {
                product: Product::new("example").unwrap(),
                source_entity: Some(EntityRef::new("audit.v1", "source", "a").unwrap()),
                event_sequence: Some(1),
            },
            evidence: vec![EntityRef::new("audit.v1", "record", "a").unwrap()],
        }
    }

    #[test]
    fn rejects_bad_names_and_ids_in_memory_and_on_the_wire() {
        for name in [
            "", " ", "a..b", ".first", "last.", "a:b", "a/b", "one\ntwo", "a☃",
        ] {
            assert!(EntityRef::new(name, "item", "a").is_err());
            assert!(Relation::new("one", name).is_err());
        }
        let mut bad = fact();
        bad.subject.kind.clear();
        let mut bad_relation = fact();
        bad_relation.relation.namespace.clear();
        let mut bad_object = fact();
        bad_object.object.id.push(' ');
        let mut bad_source = fact();
        bad_source.source.source_entity.as_mut().unwrap().id.clear();
        let mut bad_evidence = fact();
        bad_evidence.evidence[0].namespace = "a..b".into();
        for malformed in [bad, bad_relation, bad_object, bad_source, bad_evidence] {
            assert!(validate_fact(&malformed).is_err());
            let wire = serde_json::to_value(&malformed).unwrap();
            assert!(serde_json::from_value::<SemanticFact>(wire).is_err());
            assert!(SemanticProjection::derive([malformed]).is_err());
        }
    }

    #[test]
    fn projection_keeps_namespaces_provenance_and_distinct_citations() {
        let first = fact();
        let mut other = fact();
        other.evidence[0].id = "b".into();
        let view =
            SemanticProjection::derive([first.clone(), other.clone(), first.clone()]).unwrap();
        assert_eq!(view, SemanticProjection::derive([other, first]).unwrap());
        assert_eq!(view.facts.len(), 2);
        assert_eq!(view.entities.len(), 5);
        assert!(view
            .render()
            .contains("one.v1:item:a one.v1:points_to two.v1:item:a [example]"));
    }

    #[test]
    fn projection_format_is_distinct_from_the_v1_worker_protocol() {
        let projection = SemanticProjection::derive([fact()]).unwrap();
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
