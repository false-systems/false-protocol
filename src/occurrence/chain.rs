//! Stacking occurrences: the chain one loop of work forms.
//!
//! An occurrence points at the one that directly caused it (`causation_id`),
//! and every occurrence in one loop carries the same correlation key — by
//! convention, the operation id. Only a single complete path forms a stack.

use std::collections::{HashMap, HashSet};

use super::Occurrence;

/// A stack of occurrences in one loop, ordered root-first: each occurrence is
/// the causation of the next. `key` is the correlation key that names the stack.
pub struct Chain {
    pub key: String,
    occurrences: Vec<Occurrence>,
}

impl Chain {
    /// Rebuild the stack of the occurrences in `occurrences` that carry `key`,
    /// in causal order (root first). An external parent is a valid boundary.
    /// Return `None` for no matches, duplicate IDs, forks, cycles or gaps.
    pub fn stack(key: &str, occurrences: Vec<Occurrence>) -> Option<Chain> {
        let mut by_id = HashMap::new();
        let mut parents = HashSet::new();
        for event in occurrences
            .into_iter()
            .filter(|o| o.correlation_keys.iter().any(|k| k == key))
        {
            if let Some(parent) = &event.causation_id {
                if !parents.insert(parent.clone()) {
                    return None;
                }
            }
            if by_id.insert(event.id.clone(), event).is_some() {
                return None;
            }
        }
        // Walk backwards from a leaf, consuming each event at most once.
        // Any leftovers mean we only found part of the requested evidence.
        let leaf = by_id.keys().find(|id| !parents.contains(*id))?.clone();
        let mut occurrences = Vec::with_capacity(by_id.len());
        let mut next = by_id.remove(&leaf);
        while let Some(event) = next {
            next = event.causation_id.as_ref().and_then(|id| by_id.remove(id));
            occurrences.push(event);
        }
        if !by_id.is_empty() {
            return None;
        }
        occurrences.reverse();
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
        self.occurrences.is_empty()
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
    fn never_returns_a_partial_stack() {
        let a = occ("a", None);
        let b = occ("b", Some("a"));
        let c = occ("c", Some("a"));
        for events in [
            vec![a.clone(), b.clone(), c.clone()],
            vec![a.clone(), c, b.clone()],
            vec![a.clone(), occ("d", Some("external"))],
            vec![a.clone(), b.clone(), b],
            vec![a.clone(), occ("a", Some("a"))],
            vec![a, occ("x", Some("y")), occ("y", Some("x"))],
        ] {
            assert!(Chain::stack("op-1", events).is_none());
        }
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
