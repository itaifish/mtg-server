//! The placement probe on a real ONNX Runtime profile. The CPU build runs
//! every node on the CPU, so the rule must flag the network math and pass the
//! shape arithmetic, as it would on a GPU host that ran them there.

use std::path::Path;

use mtg_bot::infer::config::Device;
use mtg_bot::infer::loader::files;
use mtg_bot::infer::ort_model::placement;
use mtg_bot::infer::placement::{misplaced, off_provider, providers};

use crate::support::environment;

const FIXTURE: &str = "fixtures/parity/fixture-u00000001";
const HEAVY_OPS: [&str; 4] = ["MatMul", "Gemm", "Softmax", "LayerNormalization"];
/// The ops of the fixture's integer and boolean nodes.
const SHAPE_OPS: [&str; 12] = [
    "Add",
    "Concat",
    "ConstantOfShape",
    "Expand",
    "Gather",
    "Less",
    "Shape",
    "Slice",
    "Split",
    "Squeeze",
    "Unsqueeze",
    "Where",
];

#[test]
fn the_probe_reads_every_node_and_the_rule_flags_network_math_off_the_gpu() {
    let nodes = placement(
        &environment(),
        &Path::new(FIXTURE).join(files::MODEL),
        Device::Cpu,
    )
    .unwrap();
    assert!(!nodes.is_empty());
    assert_eq!(off_provider(&nodes, providers::CPU).len(), 0);
    let wrong = misplaced(&nodes, providers::CUDA);
    for op in HEAVY_OPS {
        assert!(
            wrong.iter().any(|node| node.op == op),
            "{op} on the CPU is not flagged"
        );
    }
    let allowed: Vec<&str> = nodes
        .iter()
        .filter(|node| !wrong.contains(node))
        .map(|node| node.op.as_str())
        .collect();
    assert!(!allowed.is_empty());
    for op in allowed {
        assert!(SHAPE_OPS.contains(&op), "{op} passes the rule");
    }
}
