//! Stacking occurrences: the chain one loop of work forms.
//!
//! An occurrence points at the one that directly caused it (`causation_id`),
//! and every occurrence in one loop carries the same correlation key — by
//! convention, the operation id. That is enough to rebuild the stack: the root
//! is the occurrence nothing in the set points at, and each occurrence after it
//! names its predecessor as its causation.

use std::collections::HashSet;

use super::Occurrence;

/// A stack of occurrences in one loop, ordered root-first: each occurrence is
/// the causation of the next. `key` is the correlation key that names the stack.
pub struct Chain {
    pub key: String,
    pub occurrences: Vec<Occurrence>,
}

impl Chain {
    /// Rebuild the stack of the occurrences in `occurrences` that carry `key`,
    /// in causal order (root first). Returns `None` when none carry the key or
    /// there is no root (every candidate is the causation of another in the
    /// set). Occurrences whose causation names an id outside the set still
    /// stack: the first such occurrence is the root of what is known.
    pub fn stack(key: &str, occurrences: Vec<Occurrence>) -> Option<Chain> {
        let in_chain: Vec<Occurrence> = occurrences
            .into_iter()
            .filter(|o| o.correlation_keys.iter().any(|k| k == key))
            .collect();
        if in_chain.is_empty() {
            return None;
        }
        let ids: HashSet<&str> = in_chain.iter().map(|o| o.id.as_str()).collect();
        let root = in_chain
            .iter()
            .find(|o| match &o.causation_id {
                None => true,
                Some(c) => !ids.contains(c.as_str()),
            })?
            .clone();

        let mut occurrences = vec![root.clone()];
        let mut current = root.id;
        while let Some(next) = in_chain
            .iter()
            .find(|o| o.causation_id.as_deref() == Some(current.as_str()))
        {
            occurrences.push(next.clone());
            current = next.id.clone();
        }
        Some(Chain {
            key: key.to_string(),
            occurrences,
        })
    }

    /// The first occurrence in the stack — the one nothing in the stack caused.
    pub fn root(&self) -> &Occurrence {
        &self.occurrences[0]
    }

    /// The most recent occurrence in the stack.
    pub fn last(&self) -> &Occurrence {
        self.occurrences.last().expect("a chain is never empty")
    }

    pub fn len(&self) -> usize {
        self.occurrences.len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn iter(&self) -> impl Iterator<Item = &Occurrence> {
        self.occurrences.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::occurrence::{OccurrenceType, Outcome, Severity};

    fn occ(id: &str, causation: Option<&str>) -> Occurrence {
        let mut o = Occurrence::new("producer", OccurrenceType::POD_RESTART)
            .with_id(id)
            .with_timestamp("2024-01-01T00:00:00Z")
            .with_schema("test", "1")
            .with_correlation_key("op-1");
        if let Some(c) = causation {
            o = o.with_causation(c);
        }
        o.build().unwrap()
    }

    #[test]
    fn stacks_root_first_by_causation() {
        let a = occ("a", None);
        let b = occ("b", Some("a"));
        let c = occ("c", Some("b"));
        let chain = Chain::stack("op-1", vec![c.clone(), a.clone(), b.clone()]).unwrap();
        let ids: Vec<&str> = chain.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
        assert_eq!(chain.root().id, "a");
        assert_eq!(chain.last().id, "c");
    }

    #[test]
    fn an_external_cause_is_the_root_of_what_is_known() {
        // b's causation names something outside this set: b is the root.
        let b = occ("b", Some("external"));
        let c = occ("c", Some("b"));
        let chain = Chain::stack("op-1", vec![c, b]).unwrap();
        let ids: Vec<&str> = chain.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["b", "c"]);
    }

    #[test]
    fn a_cycle_has_no_root() {
        // a caused b, b caused a: nothing can be the root.
        let a = occ("a", Some("b"));
        let b = occ("b", Some("a"));
        assert!(Chain::stack("op-1", vec![a, b]).is_none());
    }

    #[test]
    fn a_missing_key_stacks_nothing() {
        let a = occ("a", None);
        assert!(Chain::stack("op-2", vec![a]).is_none());
    }

    #[test]
    fn severity_and_outcome_round_trip_through_the_chain() {
        let mut a = occ("a", None);
        a = a
            .severity(Severity::Critical)
            .outcome(Outcome::Failure)
            .build()
            .unwrap();
        let chain = Chain::stack("op-1", vec![a.clone()]).unwrap();
        assert_eq!(chain.root().severity, Severity::Critical);
        assert_eq!(chain.root().outcome, Some(Outcome::Failure));
    }
}
