"""Write `prob_vectors.json` from the Python implementation in `mtg_contract.sampling`.

Run with `uv run --project bots/contract/python python bots/contract/scripts/make_prob_vectors.py`.
The Rust and Python contract tests both check the file.
"""

import json
from pathlib import Path
from typing import Any

from mtg_contract.sampling import greedy, masked_log_softmax, policy_uniform, sample, to_float32

OUTPUT = Path(__file__).resolve().parent.parent / "prob_vectors.json"
UNIFORMS = (0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 0.999999)
SEAT_NAMES = ("play", "draw")
POLICY_STREAM_KEYS: tuple[tuple[int, int, int], ...] = (
    (0, 0, 0),
    (0, 1, 0),
    (0, 0, 1),
    (12345, 0, 4),
    (12345, 1, 7001),
    (2**64 - 1, 1, 2**32 - 1),
)

CASES: tuple[tuple[str, list[float], list[bool]], ...] = (
    ("uniform", [0.0, 0.0, 0.0, 0.0], [True, True, True, True]),
    ("peaked", [8.0, 0.0, -3.5, 1.25], [True, True, True, True]),
    ("masked", [2.0, 9.0, 0.5, -1.0, 3.0], [True, False, True, False, True]),
    ("tie", [1.5, 1.5, -2.0], [True, True, True]),
    ("single_legal", [0.3, -0.7, 4.0], [False, True, False]),
    ("large_magnitude", [10000.0, 9999.0, -10000.0], [True, True, True]),
    ("tiny_gaps", [0.1, 0.1000001, 0.0999999, 0.1], [True, True, True, True]),
    (
        "long",
        [float(index % 7) * 0.37 - 1.0 for index in range(40)],
        [index % 3 != 1 for index in range(40)],
    ),
)


def case(name: str, logits: list[float], legal: list[bool]) -> dict[str, Any]:
    rounded = [to_float32(logit) for logit in logits]
    log_probs = masked_log_softmax(rounded, legal)
    return {
        "name": name,
        "logits": rounded,
        "legal": legal,
        "log_probs": log_probs,
        "greedy": greedy(log_probs, legal),
        "samples": [{"uniform": u, "action": sample(log_probs, legal, u)} for u in UNIFORMS],
    }


def main() -> None:
    cases = [case(*entry) for entry in CASES]
    uniforms = [
        {
            "policy_seed": seed,
            "seat": SEAT_NAMES[seat],
            "game_step": step,
            "uniform": policy_uniform(seed, seat, step),
        }
        for seed, seat, step in POLICY_STREAM_KEYS
    ]
    OUTPUT.write_text(json.dumps({"cases": cases, "uniforms": uniforms}, indent=2) + "\n")


if __name__ == "__main__":
    main()
