//! Reading node placement from an ONNX Runtime profile, and the rule that
//! only shape arithmetic may run off the GPU.

use crate::infer::placement::{describe, misplaced, off_provider, providers, read_profile};

const SHAPE_ON_CPU: &str = r#"{"cat": "Node", "name": "node_Concat_73_kernel_time",
    "args": {"op_name": "Concat", "provider": "CPUExecutionProvider",
             "input_type_shape": [{"int64": [1]}, {"int64": [1]}],
             "output_type_shape": [{"int64": [2]}]}}"#;
const MASK_ON_CPU: &str = r#"{"cat": "Node", "name": "node_Where_9_kernel_time",
    "args": {"op_name": "Where", "provider": "CPUExecutionProvider",
             "input_type_shape": [{"bool": [1]}, {"int64": [1]}, {"int64": [1]}],
             "output_type_shape": [{"int64": [1]}]}}"#;
const MATMUL_ON_GPU: &str = r#"{"cat": "Node", "name": "node_MatMul_4_kernel_time",
    "args": {"op_name": "MatMul", "provider": "CUDAExecutionProvider",
             "input_type_shape": [{"float": [1, 1, 64]}, {"float": [64, 64]}],
             "output_type_shape": [{"float": [1, 1, 64]}]}}"#;
const MATMUL_ON_CPU: &str = r#"{"cat": "Node", "name": "node_MatMul_5_kernel_time",
    "args": {"op_name": "MatMul", "provider": "CPUExecutionProvider",
             "input_type_shape": [{"float": [1, 1, 64]}, {"float": [64, 64]}],
             "output_type_shape": [{"float": [1, 1, 64]}]}}"#;
const SOFTMAX_ON_CPU: &str = r#"{"cat": "Node", "name": "node_Softmax_7_kernel_time",
    "args": {"op_name": "Softmax", "provider": "CPUExecutionProvider",
             "input_type_shape": [{"float": [1, 4]}],
             "output_type_shape": [{"float": [1, 4]}]}}"#;
const SHAPE_OF_FLOAT_ON_CPU: &str = r#"{"cat": "Node", "name": "node_Shape_2_kernel_time",
    "args": {"op_name": "Shape", "provider": "CPUExecutionProvider",
             "input_type_shape": [{"float": [1, 1, 47]}],
             "output_type_shape": [{"int64": [3]}]}}"#;
const SESSION_EVENT: &str = r#"{"cat": "Session", "name": "model_run", "args": {}}"#;
const FENCE_EVENT: &str =
    r#"{"cat": "Node", "name": "node_MatMul_4_fence_before", "args": {"op_name": "MatMul"}}"#;

fn profile(events: &[&str]) -> String {
    format!("[{}]", events.join(","))
}

#[test]
fn shape_arithmetic_on_the_cpu_passes_and_is_still_listed() {
    let nodes = read_profile(&profile(&[SHAPE_ON_CPU, MASK_ON_CPU, MATMUL_ON_GPU])).unwrap();
    assert!(misplaced(&nodes, providers::CUDA).is_empty());
    let off: Vec<&str> = off_provider(&nodes, providers::CUDA)
        .into_iter()
        .map(|node| node.op.as_str())
        .collect();
    assert_eq!(off, ["Concat", "Where"]);
}

#[test]
fn heavy_ops_on_the_cpu_fail() {
    let nodes = read_profile(&profile(&[
        SHAPE_ON_CPU,
        MATMUL_ON_CPU,
        SOFTMAX_ON_CPU,
        MATMUL_ON_GPU,
    ]))
    .unwrap();
    let wrong: Vec<&str> = misplaced(&nodes, providers::CUDA)
        .into_iter()
        .map(|node| node.op.as_str())
        .collect();
    assert_eq!(wrong, ["MatMul", "Softmax"]);
}

#[test]
fn a_cpu_node_with_floating_point_input_fails_even_when_its_output_is_an_integer() {
    let nodes = read_profile(&profile(&[SHAPE_OF_FLOAT_ON_CPU])).unwrap();
    assert_eq!(misplaced(&nodes, providers::CUDA).len(), 1);
}

#[test]
fn non_kernel_events_are_skipped() {
    let nodes = read_profile(&profile(&[SESSION_EVENT, FENCE_EVENT, MATMUL_ON_GPU])).unwrap();
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].provider, providers::CUDA);
}

#[test]
fn describe_names_the_op_node_and_types() {
    let nodes = read_profile(&profile(&[MATMUL_ON_CPU])).unwrap();
    let wrong = misplaced(&nodes, providers::CUDA);
    assert_eq!(
        describe(&wrong),
        "MatMul node_MatMul_5_kernel_time [float float float]"
    );
}

#[test]
fn a_profile_that_is_not_an_event_list_is_an_error() {
    assert!(read_profile("{}").is_err());
}
