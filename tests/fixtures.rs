use false_protocol::{
    context::ExecutionContextEnvelope, plugin::InitializeParams, worker::LaunchPlan,
    INITIALIZE_FIXTURE, LAUNCH_PLAN_FIXTURE, UNBOUND_CONTEXT_FIXTURE,
};

#[test]
fn runtime_fixtures_are_compatible() {
    let initialize: InitializeParams = serde_json::from_str(INITIALIZE_FIXTURE).unwrap();
    assert_eq!(initialize.requested_capabilities[0].as_str(), "work.v1");

    let context: ExecutionContextEnvelope = serde_json::from_str(UNBOUND_CONTEXT_FIXTURE).unwrap();
    assert_eq!(
        context.context_digest,
        false_protocol::digest::v1::sha256_without(&context, "context_digest").unwrap()
    );
    context.validate().unwrap();
    assert!(context.work.is_none());

    // v1 contexts can carry extension values outside the newer JSON profile.
    let mut extended = context;
    extended.extensions.insert(
        "timing".into(),
        serde_json::json!({"\u{e000}": 1.5, "\u{10000}": null}),
    );
    extended.seal().unwrap();
    assert_eq!(
        extended.context_digest,
        false_protocol::digest::v1::sha256_without(&extended, "context_digest").unwrap()
    );
    extended.validate().unwrap();

    let plan: LaunchPlan = serde_json::from_str(LAUNCH_PLAN_FIXTURE).unwrap();
    assert_eq!(plan.program, "fixture-worker");
}
