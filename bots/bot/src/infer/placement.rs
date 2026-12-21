//! Which execution provider ran each node of a network, read from an ONNX
//! Runtime profile.
//!
//! The CUDA execution provider places some nodes on the CPU on purpose. A
//! CUDA `Shape` node writes its result to CPU memory, and ONNX Runtime then
//! moves the small integer computations that read only such results onto the
//! CPU, because a copy to the GPU would cost more than the arithmetic (see
//! `GetCpuPreferredNodes` in `onnxruntime/core/framework/fallback_cpu_capability.cc`).
//! The policy network's dynamic batch, token and candidate axes make it
//! compute reshape targets this way. A node with a floating-point input or
//! output on the CPU is network math off the GPU, and the load fails.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The execution provider names ONNX Runtime writes in a profile.
pub mod providers {
    pub const CUDA: &str = "CUDAExecutionProvider";
    pub const CPU: &str = "CPUExecutionProvider";
}

/// The element types of shape and index arithmetic, as a profile names them.
const SHAPE_ELEMENT_TYPES: [&str; 3] = ["int64", "int32", "bool"];
const NODE_EVENT: &str = "Node";

/// One node as the profile records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedNode {
    pub name: String,
    pub op: String,
    pub provider: String,
    /// The element types of the node's inputs and outputs, such as `float`.
    pub element_types: Vec<String>,
}

impl PlacedNode {
    fn is_shape_arithmetic(&self) -> bool {
        self.element_types
            .iter()
            .all(|element| SHAPE_ELEMENT_TYPES.contains(&element.as_str()))
    }
}

#[derive(Deserialize)]
struct Event {
    #[serde(default)]
    cat: String,
    name: String,
    #[serde(default)]
    args: Option<NodeArgs>,
}

/// Each entry maps one element type to the tensor's dimensions.
type TypeShapes = Vec<BTreeMap<String, serde_json::Value>>;

#[derive(Deserialize)]
struct NodeArgs {
    op_name: Option<String>,
    provider: Option<String>,
    #[serde(default)]
    input_type_shape: TypeShapes,
    #[serde(default)]
    output_type_shape: TypeShapes,
}

/// The nodes in the profile text `profile`, one entry per node name. Events
/// that are not node kernel runs, such as session and fence events, are
/// skipped.
pub fn read_profile(profile: &str) -> Result<Vec<PlacedNode>, serde_json::Error> {
    let events: Vec<Event> = serde_json::from_str(profile)?;
    let nodes: BTreeMap<String, PlacedNode> = events
        .into_iter()
        .filter(|event| event.cat == NODE_EVENT)
        .filter_map(|event| {
            let args = event.args?;
            let element_types = args
                .input_type_shape
                .iter()
                .chain(&args.output_type_shape)
                .flat_map(BTreeMap::keys)
                .cloned()
                .collect();
            let node = PlacedNode {
                name: event.name,
                op: args.op_name?,
                provider: args.provider?,
                element_types,
            };
            Some((node.name.clone(), node))
        })
        .collect();
    Ok(nodes.into_values().collect())
}

/// The nodes that ran somewhere other than `provider`.
pub fn off_provider<'a>(nodes: &'a [PlacedNode], provider: &str) -> Vec<&'a PlacedNode> {
    nodes
        .iter()
        .filter(|node| node.provider != provider)
        .collect()
}

/// The nodes that ran somewhere other than `provider` and are not shape or
/// index arithmetic.
pub fn misplaced<'a>(nodes: &'a [PlacedNode], provider: &str) -> Vec<&'a PlacedNode> {
    off_provider(nodes, provider)
        .into_iter()
        .filter(|node| !node.is_shape_arithmetic())
        .collect()
}

/// `op name [types]` for each node, comma-separated, for logs and errors.
pub fn describe(nodes: &[&PlacedNode]) -> String {
    nodes
        .iter()
        .map(|node| {
            format!(
                "{} {} [{}]",
                node.op,
                node.name,
                node.element_types.join(" ")
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}
