# Bot contract

The data contract between the environment, the encoder, the actors, the
inference service and the learner. `schema.json` is the single source for
column names and types, tensor widths, vocabularies and ONNX names, and
`encoder.md` defines the observation encoding. Both languages read those two
files, so no constant is written down twice.

| Path | Contents |
|---|---|
| `schema.json` | Constants, vocabularies, token and candidate slots, trajectory columns, shard metadata keys, ONNX inputs and outputs |
| `encoder.md` | How a `PublicView` and a `DecisionPoint` become one observation row |
| `card_ids.csv`, `deck_ids.csv` | Append-only id tables, each with a `.lock` file holding its row count and SHA-256 |
| `policy.proto` | The gRPC inference service |
| `prob_vectors.json` | Shared test vectors for log-probabilities, sampling and greedy choice |
| `fixtures/` | Golden episodes and the schema messages and shards each language wrote from them |
| `rust/` | Crate `mtg-bots-contract` |
| `python/` | Package `mtg_contract`, a uv project |

## Commands

- Append new cards and decks: `python3 bots/contract/scripts/update_ids.py`.
  The server test `soak::tests_contract_ids` fails until a new card or deck
  has an id.
- Rust checks: `cargo fmt -p mtg-bots-contract --check`,
  `cargo clippy -p mtg-bots-contract --all-targets -- -D warnings` and
  `cargo test -p mtg-bots-contract`.
- Python checks, from `bots/contract/python`: `uv run ruff format --check .`,
  `uv run ruff check .`, `uv run mypy mtg_contract tests ../scripts` and
  `uv run pytest`.
- Rewrite `prob_vectors.json`: `uv run --project bots/contract/python python
  bots/contract/scripts/make_prob_vectors.py`.

## Fixtures

Each language pins the bytes it writes and decodes the bytes the other
language wrote. An edit to `schema.json` or `encoder.md` changes
`ENCODER_VERSION`, which the shards carry, so the fixtures must be written
again. Run the Rust tests with `MTG_CONTRACT_REGENERATE=1` (they fail on the
stale Python files), then the Python tests with `MTG_CONTRACT_REGENERATE=1`,
then both without it.
