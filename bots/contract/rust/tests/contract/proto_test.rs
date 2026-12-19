use std::path::PathBuf;

use prost_reflect::DescriptorPool;

const PROTO: &str = "policy.proto";
const SERVICE: &str = "mtg.bots.policy.v1.Policy";
const METHODS: [(&str, &str, &str); 2] = [
    (
        "Act",
        "mtg.bots.policy.v1.ActRequest",
        "mtg.bots.policy.v1.ActResponse",
    ),
    (
        "Sessions",
        "mtg.bots.policy.v1.Empty",
        "mtg.bots.policy.v1.SessionList",
    ),
];
const MESSAGE_FIELDS: [(&str, &[&str]); 4] = [
    (
        "mtg.bots.policy.v1.ActRequest",
        &["checkpoint_id", "observations", "uniforms", "greedy"],
    ),
    (
        "mtg.bots.policy.v1.ActResponse",
        &["results", "policy_version"],
    ),
    ("mtg.bots.policy.v1.RowResult", &["act", "error"]),
    ("mtg.bots.policy.v1.RowAct", &["action", "logp", "value"]),
];

fn pool() -> DescriptorPool {
    let contract = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let files = protox::compile([PROTO], [contract]).expect("policy.proto compiles");
    DescriptorPool::from_file_descriptor_set(files).expect("the descriptors load")
}

#[test]
fn the_policy_service_has_the_contract_methods() {
    let service = pool()
        .get_service_by_name(SERVICE)
        .expect("the Policy service exists");
    let methods: Vec<(String, String, String)> = service
        .methods()
        .map(|method| {
            (
                method.name().to_owned(),
                method.input().full_name().to_owned(),
                method.output().full_name().to_owned(),
            )
        })
        .collect();
    let expected: Vec<(String, String, String)> = METHODS
        .iter()
        .map(|(name, input, output)| {
            (
                (*name).to_owned(),
                (*input).to_owned(),
                (*output).to_owned(),
            )
        })
        .collect();
    assert_eq!(methods, expected);
}

#[test]
fn the_messages_have_the_contract_fields() {
    let pool = pool();
    for (message, fields) in MESSAGE_FIELDS {
        let names: Vec<String> = pool
            .get_message_by_name(message)
            .expect("the message exists")
            .fields()
            .map(|field| field.name().to_owned())
            .collect();
        assert_eq!(names, fields, "{message}");
    }
}
