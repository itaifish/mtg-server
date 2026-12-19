from pathlib import Path

from google.protobuf import descriptor_pb2
from grpc_tools import protoc

from mtg_contract.spec import CONTRACT_DIR

PROTO = "policy.proto"
SERVICE = "Policy"
METHODS = {
    "Act": (".mtg.bots.policy.v1.ActRequest", ".mtg.bots.policy.v1.ActResponse"),
    "Sessions": (".mtg.bots.policy.v1.Empty", ".mtg.bots.policy.v1.SessionList"),
}
MESSAGE_FIELDS = {
    "ActRequest": ["checkpoint_id", "observations", "uniforms", "greedy"],
    "ActResponse": ["results", "policy_version"],
    "RowResult": ["act", "error"],
    "RowAct": ["action", "logp", "value"],
}


def _compile(tmp_path: Path) -> descriptor_pb2.FileDescriptorProto:
    out = tmp_path / "policy.pb"
    status = protoc.main(
        ["protoc", f"--proto_path={CONTRACT_DIR}", f"--descriptor_set_out={out}", PROTO]
    )
    assert status == 0
    files = descriptor_pb2.FileDescriptorSet.FromString(out.read_bytes())
    (file,) = files.file
    return file


def test_the_policy_service_has_the_contract_methods(tmp_path: Path) -> None:
    file = _compile(tmp_path)
    (service,) = file.service
    assert service.name == SERVICE
    assert {method.name: (method.input_type, method.output_type) for method in service.method} == (
        METHODS
    )


def test_the_messages_have_the_contract_fields(tmp_path: Path) -> None:
    messages = {message.name: message for message in _compile(tmp_path).message_type}
    for name, fields in MESSAGE_FIELDS.items():
        assert [field.name for field in messages[name].field] == fields
