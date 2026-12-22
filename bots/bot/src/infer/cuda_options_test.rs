//! The CUDA execution provider options the service loads a network with.

use crate::infer::ort_model::cuda;

const DEVICE_ID: i32 = 0;
const TF32_OFF: &str = r#""use_tf32": "false""#;

#[test]
fn the_cuda_provider_turns_tf32_off() {
    let options = format!("{:?}", cuda(DEVICE_ID));
    assert!(options.contains(TF32_OFF), "{options}");
}
