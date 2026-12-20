# Bot contract

The data contract between the environment, the encoder, the actors, the
inference service and the learner. `schema.json` is the single source for
column names and types, tensor widths, vocabularies, capacities and ONNX
names, and `encoder.md` defines the observation encoding. Both languages read
those two files, so no constant is written down twice.

| Path | Contents |
|---|---|
| `schema.json` | Versions, constants, vocabularies with spare codes, token and candidate slots, the stamp keys, trajectory columns, shard metadata keys, parity tolerances, ONNX inputs with pad values and outputs |
| `encoder.md` | How a `PublicView` and a `DecisionPoint` become one observation row, and how rows become ONNX inputs |
| `encoder_version.lock` | `encoder_version` and the SHA-256 of `encoder.md` and `schema.json` |
| `card_ids.csv`, `deck_ids.csv` | Append-only id tables, each with a `.lock` file holding its row count and SHA-256 |
| `card_features.csv` | The structural feature vector of every card table row, append-only, with a `.lock` file |
| `card_parts.csv` | The feature vector of every distinct mode and activated ability, append-only, with a `.lock` file |
| `card_features_audit.md` | The collision audit of the feature table, written with it |
| `policy.proto` | The gRPC inference service |
| `prob_vectors.json` | Shared test vectors for log-probabilities, sampling, greedy choice and the policy sampling stream |
| `fixtures/` | Golden episodes, the reference encodings, the collate arrays, and the schema messages and shards each language wrote |
| `rust/` | Crate `mtg-bots-contract`, with the reference encoder in `src/encode.rs` |
| `python/` | Package `mtg_contract`, a uv project. `columnar.py` is the learner's fast reader |

## Commands

- Append new cards and decks: `python3 bots/contract/scripts/update_ids.py`.
  The engine tests in `soak::tests_contract_ids` fail until a new registry
  card, token, creature type or decklist has a row, and print the `--add`
  arguments for the rows presetDecks.json does not list.
- Append the feature rows and part rows of new cards:
  `MTG_CONTRACT_REGENERATE=1 cargo test -p mtg-engine --lib soak::tests_card_ -- --test-threads=1`.
  Without the variable the tests fail when the table, its lock or the audit is
  stale, or when two rows that behave differently share a vector.
- Rust checks: `cargo fmt -p mtg-bots-contract --check`,
  `cargo clippy -p mtg-bots-contract --all-targets -- -D warnings` and
  `cargo test -p mtg-bots-contract`.
- Python checks, from `bots/contract/python`: `uv run ruff format --check .`,
  `uv run ruff check .`, `uv run mypy mtg_contract tests ../scripts` and
  `uv run pytest`.
- Rewrite `prob_vectors.json`: `uv run --project bots/contract/python python
  bots/contract/scripts/make_prob_vectors.py`.

## Editing the spec

An edit to `encoder.md` or `schema.json` fails the version tests. Update the
hash in `encoder_version.lock`, and bump `encoder_version` in `schema.json` and
the lock when the edit changes what a row means.

## Fixtures

Each language decodes the shards and schema messages the other language
wrote. Schema messages, reference encodings and collate arrays are pinned byte
for byte. Compressed shard bytes are not, because a zstd or Arrow upgrade may
change them with no contract change. After a contract change, run the Rust
tests and then the Python tests with `MTG_CONTRACT_REGENERATE=1` twice, then
both without it.
