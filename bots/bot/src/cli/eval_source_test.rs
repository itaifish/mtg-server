use std::path::Path;

use super::{policy_source, PolicySource};

#[test]
fn an_endpoint_sends_checkpoint_seats_to_the_inference_service() {
    let root = Path::new("checkpoints");
    assert_eq!(
        policy_source(Some("10.42.1.5:50051"), Some(root)),
        PolicySource::Remote("10.42.1.5:50051")
    );
}

#[test]
fn without_an_endpoint_the_manifest_checkpoints_run_locally() {
    let root = Path::new("checkpoints");
    assert_eq!(policy_source(None, Some(root)), PolicySource::Local(root));
    assert_eq!(policy_source(None, None), PolicySource::NoCheckpoints);
}
