"""Writes fake_policy.onnx, a tiny graph with the contract's ONNX inputs and outputs.

The tests need a model that ONNX Runtime can run on the CPU and whose outputs depend on
every input, so a collate bug changes the result. The graph has no weights to train:

    logits[b, c] = 0.25 * cand_kind + 0.01 * cand_card + 0.02 * cand_part
                   + sum(cand_num[b, c, :]) + 0.001 * sum(cand_ref[b, c, :]),
                   and -5 where cand_mask is false
    value[b]     = tanh(0.001 * sum(tokens_num[b]) + 0.0001 * sum(tokens_cat[b])
                        + 0.01 * count(token_mask[b]))

The file carries no compatibility stamp. The tests add one with the stamp each case needs.

Run from this directory with:

    uv run --no-project --with onnx==1.24.0 python make_fixture_model.py
"""

from pathlib import Path

import onnx
from onnx import TensorProto, helper

OPSET = 18
IR_VERSION = 10
OUTPUT = Path(__file__).with_name("fake_policy.onnx")

KIND_WEIGHT = 0.25
CARD_WEIGHT = 0.01
PART_WEIGHT = 0.02
REF_WEIGHT = 0.001
MASKED_LOGIT = -5.0
TOKEN_NUM_WEIGHT = 0.001
TOKEN_CAT_WEIGHT = 0.0001
TOKEN_COUNT_WEIGHT = 0.01

F_CAT = "F_CAT"
F_NUM = "F_NUM"
CAND_REFS = "CAND_REFS"
CAND_NUM = "CAND_NUM"


def scalar(name: str, value: float) -> onnx.NodeProto:
    return helper.make_node(
        "Constant", [], [name], value=helper.make_tensor(name, TensorProto.FLOAT, [], [value])
    )


def axes(name: str, values: list[int]) -> onnx.NodeProto:
    return helper.make_node(
        "Constant",
        [],
        [name],
        value=helper.make_tensor(name, TensorProto.INT64, [len(values)], values),
    )


def build() -> onnx.ModelProto:
    inputs = [
        helper.make_tensor_value_info("tokens_cat", TensorProto.INT64, ["B", "T", F_CAT]),
        helper.make_tensor_value_info("tokens_num", TensorProto.FLOAT, ["B", "T", F_NUM]),
        helper.make_tensor_value_info("token_mask", TensorProto.BOOL, ["B", "T"]),
        helper.make_tensor_value_info("cand_kind", TensorProto.INT64, ["B", "C"]),
        helper.make_tensor_value_info("cand_card", TensorProto.INT64, ["B", "C"]),
        helper.make_tensor_value_info("cand_part", TensorProto.INT64, ["B", "C"]),
        helper.make_tensor_value_info("cand_ref", TensorProto.INT64, ["B", "C", CAND_REFS]),
        helper.make_tensor_value_info("cand_num", TensorProto.FLOAT, ["B", "C", CAND_NUM]),
        helper.make_tensor_value_info("cand_mask", TensorProto.BOOL, ["B", "C"]),
    ]
    outputs = [
        helper.make_tensor_value_info("logits", TensorProto.FLOAT, ["B", "C"]),
        helper.make_tensor_value_info("value", TensorProto.FLOAT, ["B"]),
    ]
    to_float = TensorProto.FLOAT
    nodes = [
        scalar("kind_weight", KIND_WEIGHT),
        scalar("card_weight", CARD_WEIGHT),
        scalar("part_weight", PART_WEIGHT),
        scalar("ref_weight", REF_WEIGHT),
        scalar("masked_logit", MASKED_LOGIT),
        scalar("token_num_weight", TOKEN_NUM_WEIGHT),
        scalar("token_cat_weight", TOKEN_CAT_WEIGHT),
        scalar("token_count_weight", TOKEN_COUNT_WEIGHT),
        axes("last_axis", [2]),
        axes("row_axes", [1, 2]),
        axes("token_axis", [1]),
        helper.make_node("Cast", ["cand_kind"], ["kind_f"], to=to_float),
        helper.make_node("Mul", ["kind_f", "kind_weight"], ["kind_term"]),
        helper.make_node("Cast", ["cand_card"], ["card_f"], to=to_float),
        helper.make_node("Mul", ["card_f", "card_weight"], ["card_term"]),
        helper.make_node("Cast", ["cand_part"], ["part_f"], to=to_float),
        helper.make_node("Mul", ["part_f", "part_weight"], ["part_term"]),
        helper.make_node("ReduceSum", ["cand_num", "last_axis"], ["num_term"], keepdims=0),
        helper.make_node("Cast", ["cand_ref"], ["ref_f"], to=to_float),
        helper.make_node("ReduceSum", ["ref_f", "last_axis"], ["ref_sum"], keepdims=0),
        helper.make_node("Mul", ["ref_sum", "ref_weight"], ["ref_term"]),
        helper.make_node("Add", ["kind_term", "card_term"], ["logit_k"]),
        helper.make_node("Add", ["logit_k", "part_term"], ["logit_a"]),
        helper.make_node("Add", ["logit_a", "num_term"], ["logit_b"]),
        helper.make_node("Add", ["logit_b", "ref_term"], ["logit_c"]),
        helper.make_node("Where", ["cand_mask", "logit_c", "masked_logit"], ["logits"]),
        helper.make_node("ReduceSum", ["tokens_num", "row_axes"], ["tnum_sum"], keepdims=0),
        helper.make_node("Mul", ["tnum_sum", "token_num_weight"], ["tnum_term"]),
        helper.make_node("Cast", ["tokens_cat"], ["tcat_f"], to=to_float),
        helper.make_node("ReduceSum", ["tcat_f", "row_axes"], ["tcat_sum"], keepdims=0),
        helper.make_node("Mul", ["tcat_sum", "token_cat_weight"], ["tcat_term"]),
        helper.make_node("Cast", ["token_mask"], ["tmask_f"], to=to_float),
        helper.make_node("ReduceSum", ["tmask_f", "token_axis"], ["tcount"], keepdims=0),
        helper.make_node("Mul", ["tcount", "token_count_weight"], ["tcount_term"]),
        helper.make_node("Add", ["tnum_term", "tcat_term"], ["value_b"]),
        helper.make_node("Add", ["value_b", "tcount_term"], ["value_c"]),
        helper.make_node("Tanh", ["value_c"], ["value"]),
    ]
    graph = helper.make_graph(nodes, "fake_policy", inputs, outputs)
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", OPSET)])
    model.ir_version = IR_VERSION
    model.producer_name = "mtg-bot fixtures"
    onnx.checker.check_model(model, full_check=True)
    return model


if __name__ == "__main__":
    OUTPUT.write_bytes(build().SerializeToString())
