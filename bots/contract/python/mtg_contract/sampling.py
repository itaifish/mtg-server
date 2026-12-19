"""Log-probabilities and action choice from one row of logits, as `encoder.md` fixes them."""

import hashlib
import math
import struct
from collections.abc import Sequence

from mtg_contract.spec import spec

POLICY_STREAM_DOMAIN = b"mtg-bots-policy-uniform-v1"
UNIFORM_BITS = 53
WORD_BITS = 64
WORD_BYTES = 8
SEED_FORMAT = "<Q"
SEAT_FORMAT = "<B"
STEP_FORMAT = "<I"


def to_float32(value: float) -> float:
    packed: float = struct.unpack("f", struct.pack("f", value))[0]
    return packed


def _check(values: Sequence[float], legal: Sequence[bool]) -> None:
    if len(values) != len(legal):
        raise ValueError(f"{len(values)} values but {len(legal)} mask entries")
    if not any(legal):
        raise ValueError("no candidate is legal")


def masked_log_softmax(logits: Sequence[float], legal: Sequence[bool]) -> list[float]:
    _check(logits, legal)
    rounded = [to_float32(logit) for logit in logits]
    legal_logits = [logit for logit, ok in zip(rounded, legal, strict=True) if ok]
    peak = max(legal_logits)
    log_total = math.log(sum(math.exp(logit - peak) for logit in legal_logits))
    masked = to_float32(spec().constants.MASKED_LOG_PROB)
    return [
        to_float32(logit - peak - log_total) if ok else masked
        for logit, ok in zip(rounded, legal, strict=True)
    ]


def sample(log_probs: Sequence[float], legal: Sequence[bool], uniform: float) -> int:
    _check(log_probs, legal)
    if not 0.0 <= uniform < 1.0:
        raise ValueError(f"the uniform draw {uniform} is outside [0, 1)")
    running = 0.0
    last_legal = 0
    for position, (log_prob, ok) in enumerate(zip(log_probs, legal, strict=True)):
        if not ok:
            continue
        last_legal = position
        running += math.exp(to_float32(log_prob))
        if running > uniform:
            return position
    return last_legal


def greedy(log_probs: Sequence[float], legal: Sequence[bool]) -> int:
    _check(log_probs, legal)
    best: tuple[int, float] | None = None
    for position, (log_prob, ok) in enumerate(zip(log_probs, legal, strict=True)):
        rounded = to_float32(log_prob)
        if ok and (best is None or rounded > best[1]):
            best = (position, rounded)
    if best is None:
        raise ValueError("no candidate is legal")
    return best[0]


def policy_uniform(policy_seed: int, seat: int, game_step: int) -> float:
    """The uniform draw for one decision, as `policy_uniform` in `rust/src/sampling.rs`."""
    digest = hashlib.sha256(
        POLICY_STREAM_DOMAIN
        + struct.pack(SEED_FORMAT, policy_seed)
        + struct.pack(SEAT_FORMAT, seat)
        + struct.pack(STEP_FORMAT, game_step)
    ).digest()
    bits = int.from_bytes(digest[:WORD_BYTES], "big") >> (WORD_BITS - UNIFORM_BITS)
    return bits / (1 << UNIFORM_BITS)
