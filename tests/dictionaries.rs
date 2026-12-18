use false_protocol::{validate_fact, SemanticFact, SemanticProjection};
use serde_json::{json, Value};

fn reference(namespace: &str, kind: &str, id: &str) -> Value {
    json!({"namespace": namespace, "kind": kind, "id": id})
}

fn claim(subject: Value, vocabulary: &str, verb: &str, object: Value, record: &str) -> Value {
    json!({
        "subject": subject,
        "relation": {"namespace": vocabulary, "name": verb},
        "object": object,
        "source": {"product": "example", "source_entity": reference("audit.v1", "claim", record)},
        "evidence": [reference("audit.v1", "observation", "observed")]
    })
}

#[test]
fn wire_cannot_silently_drop_misspelled_provenance_or_evidence() {
    let mut wire = claim(
        reference("one", "item", "a"),
        "one",
        "references",
        reference("two", "item", "b"),
        "original",
    );
    let mut wrong = wire.clone();
    wrong["evidnce"] = wrong.as_object_mut().unwrap().remove("evidence").unwrap();
    assert!(serde_json::from_value::<SemanticFact>(wrong).is_err());
    wire["source"]["source_entitiy"] = wire["source"]
        .as_object_mut()
        .unwrap()
        .remove("source_entity")
        .unwrap();
    assert!(serde_json::from_value::<SemanticFact>(wire).is_err());
}

#[test]
fn an_unregistered_domain_can_exchange_a_claim() {
    let wire = claim(
        reference("library.v1", "book", "42"),
        "library.v1",
        "written_by",
        reference("library.v1", "author", "42"),
        "catalog:42",
    );
    let fact: SemanticFact = serde_json::from_value(wire.clone()).unwrap();
    validate_fact(&fact).unwrap();
    assert_eq!(serde_json::to_value(&fact).unwrap(), wire);
    let view = SemanticProjection::derive([fact.clone(), fact]).unwrap();
    assert_eq!(view.facts.len(), 1);
    assert!(view.render().contains("library.v1"));
}

// These example dictionaries share the public protocol, not implementations.
// In production each consumer owns its rules and pins the vocabulary version.
mod platform {
    use false_protocol::SemanticFact;

    pub fn allows(fact: &SemanticFact) -> bool {
        let ns = "platform.v1";
        fact.subject.namespace == ns
            && fact.relation.namespace == ns
            && fact.object.namespace == ns
            && matches!(
                (
                    fact.subject.kind.as_str(),
                    fact.relation.name.as_str(),
                    fact.object.kind.as_str()
                ),
                ("attempt", "belongs_to", "session") | ("session", "bound_to", "work")
            )
    }
}

mod sdlc {
    use false_protocol::SemanticFact;

    pub fn allows(fact: &SemanticFact) -> bool {
        let ns = "sdlc.v1";
        fact.subject.namespace == ns
            && fact.relation.namespace == ns
            && matches!(
                (
                    fact.subject.kind.as_str(),
                    fact.relation.name.as_str(),
                    fact.object.namespace.as_str(),
                    fact.object.kind.as_str()
                ),
                ("check", "supports", "sdlc.v1", "land")
                    | ("land", "records", "sdlc.v1", "knowledge")
                    | ("check", "verifies", "platform.v1", "work")
            )
    }
}

fn read(wire: Value) -> SemanticFact {
    let fact = serde_json::from_value(wire).unwrap();
    validate_fact(&fact).unwrap();
    fact
}

#[test]
fn dictionaries_own_direction_and_meaning() {
    for (ns, left, relation, right) in [
        ("platform.v1", "attempt", "belongs_to", "session"),
        ("platform.v1", "session", "bound_to", "work"),
        ("sdlc.v1", "check", "supports", "land"),
        ("sdlc.v1", "land", "records", "knowledge"),
    ] {
        let mut fact = read(claim(
            reference(ns, left, "1"),
            ns,
            relation,
            reference(ns, right, "2"),
            "proof",
        ));
        assert_eq!(platform::allows(&fact), ns == "platform.v1");
        assert_eq!(sdlc::allows(&fact), ns == "sdlc.v1");
        std::mem::swap(&mut fact.subject, &mut fact.object);
        validate_fact(&fact).unwrap();
        assert!(!platform::allows(&fact) && !sdlc::allows(&fact));
    }
}

#[test]
fn a_dictionary_can_refer_to_another_domains_public_terms() {
    let mut fact = read(claim(
        reference("sdlc.v1", "check", "1"),
        "sdlc.v1",
        "verifies",
        reference("platform.v1", "work", "1"),
        "report",
    ));
    assert!(sdlc::allows(&fact));
    assert!(!platform::allows(&fact));
    fact.object.namespace = "platform.v2".into();
    validate_fact(&fact).unwrap();
    assert!(!sdlc::allows(&fact));
}

#[test]
fn branches_joins_and_corrections_keep_their_own_records() {
    let edge = |from, to, record| {
        read(claim(
            reference("build", "step", from),
            "build",
            "triggers",
            reference("build", "step", to),
            record,
        ))
    };
    let edges = [
        edge("a", "b", "ab"),
        edge("a", "c", "ac"),
        edge("b", "d", "bd"),
        edge("c", "d", "cd"),
    ];
    // Both branches cite the same observation. Correct only the b -> d claim.
    let earlier = edges[2].source.source_entity.as_ref().unwrap();
    assert_eq!(edges[2].evidence, edges[3].evidence);
    assert_ne!(Some(earlier), edges[3].source.source_entity.as_ref());
    let mut replacement = edge("b", "e", "be");
    replacement.evidence[0].id = "reviewed".into();
    let replacement_ref = replacement.source.source_entity.as_ref().unwrap();
    let correction = read(claim(
        serde_json::to_value(replacement_ref).unwrap(),
        "audit.v1",
        "corrects",
        serde_json::to_value(earlier).unwrap(),
        "review",
    ));
    let view = SemanticProjection::derive(
        edges
            .iter()
            .cloned()
            .chain([replacement.clone(), correction.clone()]),
    )
    .unwrap();
    assert_eq!(view.facts.len(), 6);
    assert_eq!(&correction.subject, replacement_ref);
    assert_eq!(&correction.object, earlier);
    assert!(view.facts.contains(&replacement));
    assert!(view.facts.contains(&correction));
    for original in &edges {
        assert!(view.facts.contains(original));
    }
}
