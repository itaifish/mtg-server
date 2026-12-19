# Observation encoding

This file and `schema.json` define how the encoder turns one `PublicView` and one
`DecisionPoint` into one observation row, and how a row becomes ONNX inputs. The
reference encoder is `rust/src/encode.rs`.

## Versions

- `encoder_version` in `schema.json` is an integer. A person bumps it when an edit
  changes what a row means. Every shard, checkpoint and request carries it, and
  a reader rejects a different value.
- `encoder_version.lock` pins `encoder_version` next to the hex SHA-256 of
  `sha256(encoder.md) || sha256(schema.json)`. The contract tests fail after any
  edit to either file. A wording fix updates the hash only. A change to the
  encoding bumps `encoder_version` too.
- `.gitattributes` checks both files out with LF line ends, so the hash is the
  same on every machine.

## Compatibility stamp

The stamp has the keys `schema.json` lists under `stamp`: the schema and encoder
versions, and the row count and SHA-256 of each id table. A table's SHA-256 covers
the CSV header and its first `rows` rows, byte for byte. Shards carry the stamp as
Arrow schema metadata, ONNX checkpoints as `metadata_props`, and `ActRequest`
observation streams as Arrow schema metadata.

A reader accepts a stamp when:

1. the schema and encoder versions equal the reader's;
2. each stamped table is the reader's table or a prefix of it.

A stamp that names more rows than the reader has fails, and the reader must be
rebuilt with the newer contract. The inference service rejects a request whose
stamp it does not accept.

## Id tables

- `card_ids.csv` rows are append-only. Row 0 is `<pad>` and row 1 is
  `<unknown>`, a card the observing seat cannot name. A row names a printed card,
  a token as `token:<name>`, or a creature type as `creature_type:<name>`.
- `deck_ids.csv` has one row per (preset slug, decklist SHA-256). An edited
  decklist gets a new row and a new id. The decklist hash is `decklist_sha256` in
  `rust/src/ids.rs`.
- `CARD_CAPACITY` is the size of the card embedding. A card id at or above it
  encodes as `<unknown>`, and `update_ids.py` refuses to grow the table past it.
- Deck ids stop below `POSTERIOR_OTHER_SLOT`. `DECK_CAPACITY` is the size of the
  deck embedding and the width of `posterior`.
- `update_ids.py` never renumbers. It refuses to run when a table does not match
  its lock, or when a lock exists without its table.

## Rows

An observation row has a token list, a candidate list and the acting seat's
`deck_id`. A trajectory row adds the chosen candidate and the step columns.

- The token list has between 1 and `MAX_TOKENS` tokens, and the candidate list
  between 1 and `MAX_CANDIDATES` candidates. The encoder fails on a view that
  needs more. The actor then aborts the game, logs the view and counts it in
  the `EncoderOverflows` metric. It never drops a token to fit.
- A trajectory row has at least 2 candidates, because the environment applies a
  decision with one candidate by itself. An episode with no such decision is not
  written, and the actor counts it in `EmptyEpisodes`.
- `opponent_deck_id`, `game_seed` and `policy_seed` are privileged. They are not
  observation columns, and no model input may read them.
- Log-probabilities and logits stay float32. `MASKED_LOG_PROB` overflows in
  float16.

## Values

- A categorical slot holds a vocabulary code. Code 0 means "none" in every
  vocabulary except `seat` and `mode`, so a slot that does not apply holds 0.
  Codes from a vocabulary's name count up to its `capacity` are spare: a value
  appended there keeps the embedding sizes.
- The trajectory column `seat` uses the `seat` vocabulary (play is 0). The
  token slot `seat` uses `seat_slot` (play is 1), because 0 there means "none".
- `card_id` holds a `card_ids.csv` row.
- `link` and `link_second` hold a token index, or `NO_REF` for none.
- A numeric slot holds the raw value divided by the slot's `scale`, with no
  clipping. A boolean is 1.0 or 0.0. A slot that does not apply is 0.0.
- `controller`, `owner`, `priority` and `active_player` are relative to the
  observing seat: `self` or `opponent`.
- `reserved_*` slots hold 0 and give a later feature room without changing
  `F_CAT`, `F_NUM` or `CAND_NUM`.

## Handles

Each observing seat has a separate `HandleAllocator`. A seat's handles count up in
the order it first sees objects. Objects first seen in the same observation get
handles in the order of their public features, with the environment's object key
breaking ties between objects that look the same. That key must not depend on
hidden order. An object that enters a hidden zone loses its handle.

## Token order

1. Index 0: the global token.
2. Index 1: the observing seat's player token. Index 2: the opponent's.
3. One object token per object that is not grouped, sorted by zone code, then
   controller (self first), then handle.
4. One group token per (zone, owner, `card_id`) with grouped cards, sorted by
   zone code, owner (self first), then `card_id`.
5. One prefix token per earlier pick in the current action, in pick order.

## Groups

A graveyard or face-up exile card joins its group only when:

1. it has no counters;
2. it has no linked effect;
3. no candidate, prefix pick or other object references it.

Every other card is an object token, so a candidate can point at any card it
names, for example a reanimation target or a delve card.

## Token slots

| Token | Categorical slots | Numeric slots |
|---|---|---|
| global | `token_type`, `phase`, `decision_kind`, `priority`, `active_player`, `seat` | `turn`, `turns_remaining`, `posterior` |
| player | `token_type`, `controller` | `life`, `hand_size`, `library_size`, the six `pool_*` slots, `spells_cast_this_turn`, `lands_played_this_turn`, `poison`, `energy`, `mulligans` |
| object | `token_type`, `card_id`, `zone`, `controller`, `owner`, `link`, `link_second`, `combat`, `stack_kind`, `chosen_color` | `power`, `toughness`, `damage`, `is_creature`, `is_land`, `tapped`, `summoning_sick`, `face_down`, `is_token`, the four `counters_*` slots, `stack_position`, `library_position` |
| group | `token_type`, `card_id`, `zone`, `owner` | `count` |
| prefix | `token_type`, `cand_kind`, `card_id`, `link`, `link_second` | `prefix_position`, `prefix_index`, `prefix_ability` |

Details per slot:

- `phase` is `pregame` during mulligans.
- `posterior` is 64 wide. Slot `k` holds the probability that the opponent plays
  the list with `deck_id` `k`. Slot `POSTERIOR_OTHER_SLOT` holds the mass on a
  list the manifest does not name. `Posterior::from_revealed` computes it from the
  manifest prior and the opponent's revealed cards only.
- An object's `card_id` is `<unknown>` when the observing seat cannot name it, for
  example a face-down card it does not control. A token uses its `token:` row.
- On the battlefield, `link` is the permanent an Aura or Equipment is attached
  to. `link_second` is what an attacker attacks (a player or a planeswalker or
  battle) or the attacker a blocker blocks, and `combat` says which.
- On the stack, `link` is the first target, and position 0 is the top.
- `is_creature` is 1.0 exactly when the permanent is a creature now, and only
  then do `power`, `toughness` and `damage` apply.
- `library_position` applies to a library card whose position the seat knows,
  such as after a scry, with 0 the top card. A card the seat sees during a search
  has no position.
- A prefix token copies its pick: `cand_kind`, the named `card_id`, both
  references, `prefix_index` from the pick's `index`, and `prefix_ability` from
  its `ability_index`.

## Candidates

- `cand_kind` holds the candidate's code.
- `cand_card` holds the row a `name_card` or `creature_type` candidate names, and
  0 otherwise. A `name_card` decision has one candidate per named card table row.
- `cand_ref` holds two token indices. A reference to a player is that player's
  token (1 or 2). A missing reference is `NO_REF`. A reference to a handle with no
  object token is an encoder error.
- `cand_num` holds `index` (a mode number, an X or other number, a division
  amount, an order position or a `color` code, raw), `index_scaled` (the same
  divided by 20), `mana_value`, `life_paid` and `ability_index`. For
  `activate_ability`, `ability_index` is 1 plus the ability's position among the
  activated abilities printed on the source, so two abilities of one permanent
  differ. It is 0 for every other kind.
- The mulligan decision has the candidates `keep` and `mulligan`. Choosing the
  cards to put on the bottom is `choose_objects`.

## Candidate order

Candidates are in canonical order: by `cand_kind` code, then `cand_card`, then
the two references with `NO_REF` first, then `cand_num` in order. Every key is
public, so the order cannot show the engine's library order. The environment
calls `encode::canonicalize` before it shows a point to a policy, so the action
index means the same candidate everywhere. Two candidates that encode the same
are one choice, and the environment merges them first.

## Episodes and value targets

- `step` counts this seat's rows from 0. `game_step` is the decision's position
  among all decisions of the game, both seats and forced decisions included, so
  the two seats' episodes interleave back into one game.
- `game_seed` is the engine's `GameState` seed. The engine draws the shuffles and
  every in-game random choice from that one stream.
- `reward` is +1, -1 or 0 on the last row and 0 elsewhere.
- `terminal` marks a last row the rules ended. `turn_cap` marks a last row that
  reached `TURN_CAP` turns. Both are terminal for value targets: the turn cap is
  a draw with reward 0, and the learner never bootstraps past it.
- The discount `gamma` applies once per trajectory row, which is one policy
  decision. Experiment 1 uses `gamma = 1`.
- `policy_version` and `checkpoint_id` are null for behavior-cloning rows.
- `opponent` is `checkpoint:<checkpoint-id>` or `bot:<name>@<version>`.

## Sampling

`prob_vectors.json` holds shared test vectors for these rules.

- The network outputs logits. Log-probabilities are a log-softmax over the legal
  logits, computed in float64 after subtracting the largest legal logit, then
  rounded to float32. A masked candidate gets `MASKED_LOG_PROB`. The inference
  service applies this rule, so `behavior_logp` follows from the logits.
- The uniform draw of a decision is `policy_uniform(policy_seed, seat,
  game_step)` in `rust/src/sampling.rs`: the first 8 bytes of
  `SHA-256("mtg-bots-policy-uniform-v1" || policy_seed as u64 LE || seat code as
  u8 || game_step as u32 LE)` read big-endian, shifted right by 11 bits and
  divided by 2^53.
- Sampling with draw `u` picks the first legal index whose running sum of
  `exp(log_prob)` in float64 exceeds `u`. When rounding leaves the total at or
  below `u`, it picks the last legal index.
- The greedy action is the legal index with the largest log-probability, the
  lowest index on a tie.

## ONNX inputs

`rust/src/collate.rs` and `python/mtg_contract/columnar.py` build the inputs, and
`fixtures/collate.json` pins both.

1. `T` is the largest token count in the batch and `C` the largest candidate
   count.
2. A mask is true for a real token or candidate and false for padding.
3. Every padded position holds the input's `pad` value in `schema.json`.
4. Token references in `cand_ref`, `link` and `link_second` are shifted up by
   `REF_SHIFT`, so 0 means "no reference". ONNX `Gather` reads index -1 as the
   last token, so an unshifted `NO_REF` would read a real token.
5. The model's logits at padded candidates are ignored.

The parity golden file holds observation rows with the expected `logits` and
`value`. `parity::compare_row` compares two runtimes' outputs as
log-probabilities with the `parity` tolerances in `schema.json`.
