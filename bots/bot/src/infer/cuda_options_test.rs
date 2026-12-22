//! The CUDA execution provider options the service loads a network with.

use std::num::NonZeroUsize;

use crate::infer::ort_model::cuda;

const DEVICE_ID: i32 = 0;
const TF32_OFF: &str = r#""use_tf32": "false""#;
const ARENA_BYTES: usize = 1536 * 1024 * 1024;
const MEMORY_LIMIT: &str = r#""gpu_mem_limit": "1610612736""#;
const MEMORY_LIMIT_KEY: &str = "gpu_mem_limit";
const NEXT_POWER_OF_TWO: &str = r#""arena_extend_strategy": "kNextPowerOfTwo""#;

fn options(arena_bytes: Option<NonZeroUsize>) -> String {
    format!("{:?}", cuda(DEVICE_ID, arena_bytes))
}

#[test]
fn the_cuda_provider_turns_tf32_off() {
    let options = options(None);
    assert!(options.contains(TF32_OFF), "{options}");
}

#[test]
fn an_arena_limit_reaches_the_cuda_provider() {
    let options = options(NonZeroUsize::new(ARENA_BYTES));
    assert!(options.contains(MEMORY_LIMIT), "{options}");
    assert!(options.contains(NEXT_POWER_OF_TWO), "{options}");
}

#[test]
fn without_a_limit_the_cuda_provider_sets_none() {
    let options = options(None);
    assert!(!options.contains(MEMORY_LIMIT_KEY), "{options}");
}
