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
- `features_version` in `schema.json` is an integer for the rows of
  `card_features.csv`. A person bumps it when an edit changes an existing feature
  row, for example a rules fix to a card's definition, a new walker rule or a new
  bucket layout. It never changes `encoder_version`, because a checkpoint holds the
  feature rows it trained with.
- `.gitattributes` checks both files out with LF line ends, so the hash is the
  same on every machine.

## Compatibility stamp

The stamp has the keys `schema.json` lists under `stamp`: the schema, encoder and
features versions, and the row count and SHA-256 of `card_ids.csv`, of
`card_features.csv` and of `card_parts.csv`. A checkpoint's stamp names the
feature and part rows its graph holds. Every checkpoint state keeps the CSV text
of the feature and part rows the network trained with and their stamp. The learner checks the text against the stamp's
SHA-256 when it reads the state back, builds the network from those rows on a
resume or a warm start, and exports and records that stamp. A table's SHA-256
covers the CSV header and its first `rows` rows, byte for byte. Shards carry the stamp as Arrow schema metadata, ONNX
checkpoints as `metadata_props`, and `ActRequest` observation streams as Arrow
schema metadata.

`deck_ids.csv` is not in the stamp, because no model input reads a preset. A
shard names the deck table its preset labels index with the `deck_table_rows`
and `deck_table_sha256` metadata keys, and a reader checks them with the same
prefix rule.

A reader accepts a stamp when:

1. the schema and encoder versions equal the reader's;
2. the card table is the reader's table or a prefix of it;
3. under the reader's `features_version`, the feature table and the part table
   are each the reader's table or a prefix of it. A stamp from another features
   version names rows the checkpoint holds, so the reader does not check them.

A stamp that names more rows than the reader has fails, and the reader must be
rebuilt with the newer contract.

A loaded checkpoint serves a request when both stamps pass the reader and:

1. their schema and encoder versions are equal;
2. the checkpoint's card table is a prefix of the request's;
3. the checkpoint's part table and the request's are each the reader's part
   table or a prefix of it.

The feature table and `features_version` do not matter, because the network
holds the rows it trained with. A request names a candidate's part by its row,
so a checkpoint whose part rows are numbered another way, such as one from
another features version, does not serve. A card id or a part row past the
checkpoint's rows reads as `<unknown>`. The inference service rejects a request
it cannot serve.

## Id tables

- `card_ids.csv` rows are append-only. Row 0 is `<pad>` and row 1 is
  `<unknown>`, a card the observing seat cannot name. A row names a printed card,
  a token as `token:<name>`, or a creature type as `creature_type:<name>`.
- `deck_ids.csv` has one row per (preset slug, decklist SHA-256). An edited
  decklist gets a new row and a new id. The decklist hash is `decklist_sha256` in
  `rust/src/ids.rs`. Deck ids are evaluation labels only, and the table holds at
  most `DECK_TABLE_CAPACITY` rows, the `uint16` range of the preset columns.
- `CARD_CAPACITY` is the size of the card embedding. A card id at or above it
  encodes as `<unknown>`, and `update_ids.py` refuses to grow the table past it.
- Every registry card has a row, whether or not a preset plays it, and so does
  every token and creature type a registry card makes. A card the engine adds
  later joins by an explicit append once its ids, its feature row and the
  environment fuzz pass.
- `update_ids.py` never renumbers. It refuses to run when a table does not match
  its lock, or when a lock exists without its table.

## Card features

`card_features.csv` holds one row per `card_ids.csv` row, in id order, with
`F_CARD` integer columns. `schema.json` lists the layout under `card_features`:
the named fixed columns, `reserved_fixed` spare columns that hold 0, then
`path_buckets` path buckets and `amount_buckets` amount buckets.
`rust/src/features.rs` computes a row from the serialized `CardDefinition`, and
the engine test `soak::tests_card_features` writes the table, its lock and
`card_features_audit.md`.

The fixed columns:

1. `unknown_card` is 1 on the `<unknown>` row only. `token_row` and
   `creature_type_row` mark `token:` and `creature_type:` rows.
2. `unrecognized` counts values the walker has no column for, such as a new card
   type or mana symbol. The engine test fails while any row has one.
3. The mana cost: `mana_value` by CR 202.3, `generic`, `x` and one `pip_*` count
   per symbol kind.
4. One count per color, card type, supertype and basic land type.
5. `power`, `toughness`, `loyalty` and `defense`, each with a `has_*` flag.
6. `modal` and `back_face` flags.

The hashed buckets come from a walk over `features::semantic` of the card's
JSON, which keeps what the card does and drops which card it is and where the
engine implements it:

1. Display text goes at every depth: the keys in `features::TEXT_KEYS`
   (`description`, `label`, `oracle_id`, `prompt`, `reminder`, `rules_text`,
   `text`), and `name` everywhere except under a `filter`, where it selects
   cards by name.
2. Namespace layers go: an `Extended` key, and a module variant directly under
   the variant that wraps its enum lift what they wrap into their parent.
   `card_modules.csv` lists the (wrapper, module) pairs, such as
   (`Extended`, `Reanimator`) and (`Rule`, `Ponza`). The engine names those
   modules after the preset decks they were written for, so the segment would
   tell the model a card's deck family. The engine test derives the list from
   the engine source, where a module is a file under `src/game` that declares
   an enum named after the file with the suffix `Effect`, `Rule`, `Filter`,
   `Value` or `Condition`, and fails when the file is stale.

Every node of the walk has a path: the object keys from the card's root, with
array positions left out except in two arrays, whose items add a `#<position>`
segment so the vector says which item a candidate picks:

1. `casting/modes/options` counts from 0, as a `mode` candidate's `index` does.
2. The activated abilities of one zone, `abilities/activated/<zone>`, count
   from 1, as an `activate_ability` candidate's `ability_index` does.

1. An object value (a struct, or an enum variant with fields) adds its path.
2. A string, which is also how a unit enum variant serializes, adds its path
   with `=<value>` as the last segment.
3. `true` adds its path with `=true`. `false`, `null`, 0 and empty values add
   nothing.
4. A nonzero integer adds its path, and adds its value to the amount buckets
   of that path.

A path is added whole and, when it has more than two segments, as its last two
segments, so the same effect under a spell and under an ability shares buckets.
A path inside an indexed array is also added as `#<position>|` followed by its
last two segments, so "ability 2 deals damage" shares buckets across cards.
Each added path increments `hashes_per_path` buckets of its kind. Bucket `k` of
a path is the first 8 bytes of `SHA-256(hash_domain || 0 || kind || 0 || k as
u64 LE || 0 || path)`, read big-endian, modulo the bucket count, where `kind`
is `path` or `amount`. A `creature_type:<name>` row adds the path
`subtypes/=<name>`, which a creature of that type adds too. A token row is the
token's definition as a card.

`card_features_audit.md` reports the paths per bucket of each kind, every pair
of rows that share a vector with a judgment on each, and the nearest rows that
behave differently. With 4096 path buckets and 3 hashes per path there are
C(4098, 3), about 1.15e10, bucket multisets. The 5788 distinct registry paths
carry 4.24 paths per bucket, and the chance that any two share buckets is about
0.15%. At four times the registry it is about 2.3%, with 17 paths per bucket.
The engine test fails when:

1. two rows whose `semantic` values differ share a vector;
2. two distinct paths of one kind that the registry emits land in the same
   buckets, since two cards that differ only by those paths would share a
   vector;
3. a row has an `unrecognized` value;
4. a segment or an `=value` of any emitted path is a module name. A subtype is
   exempt, because it is printed on the card (the Eldrazi creature type), and so
   are the reviewed rules words in the test's `MODULE_WORD_JUDGMENTS`.

## Card parts

`card_parts.csv` holds one row per distinct mode and activated ability of the
card table's cards and tokens, front and back faces, in the order the cards
first have them. Rows 0 and 1 are `<none>` and `<unknown>`. A row is the walk of
the part's `semantic` JSON from a root of `mode` or `ability`, in the columns of
`card_features.csv`, so it says what the part does and not which card has it.
Its key is `features::part_key`, the SHA-256 of the root and that JSON, and two
cards with the same ability share one row. The engine test
`soak::tests_card_parts` writes the table and its lock.

The environment fills `cand_part` from the part as the engine has it now:

1. `activate_ability` and `mana_source` candidates read the source's effective
   activated abilities in its zone (CR 613), numbered as the engine numbers them.
2. A `mode` candidate of a spell being cast reads that spell's
   `casting/modes/options`, also when the engine asks the modes as a
   resolution casts the spell.
3. A `mode` candidate of a choice of modes an ability makes as it resolves or
   goes on the stack (CR 700.2) reads the mode's effect as a mode with that one
   effect. The table holds such modes and the activated abilities a registry
   card's effects grant (CR 613.1f), found in each card's definition.
4. A part no row holds, such as an ability the engine builds that no registry
   definition holds, is `<unknown>`. A `mode` candidate of a choice whose
   options have no effect the engine holds, such as the order of triggers, is
   `<none>`.

The table follows the feature table lifecycle below: its lock holds the
`features_version`, it only grows within one version, and the learner keeps the
rows it trained with. The network reads a part at or above its row count as
`<unknown>`.

## Feature table lifecycle

- `card_features.lock` holds the row count, the SHA-256 and the
  `features_version` the rows were computed for. A reader rejects a table
  computed for another `features_version`.
- Within one `features_version` the table only grows. The engine test fails when
  a row the lock holds changes, and regenerating refuses to rewrite such a row.
  A change to an existing row, including one an engine fix to a card causes,
  needs a `features_version` bump. New runs then train with the new rows, and
  checkpoints keep theirs.
- A card the engine adds later joins by an explicit append once its ids, its
  feature row and the environment fuzz pass.
- The model reads a row as `sign(x) * ln(1 + |x|)` of each value. The learner
  keeps the rows it trained with as a constant: a buffer saved in the
  checkpoint and an initializer in the ONNX graph, so a checkpoint never reads
  a newer table.
- A card id at or above the checkpoint's `card_features_rows` reads as
  `<unknown>`, in the ONNX graph and in the Rust inference runtime before the
  graph runs. A card appended after training therefore reaches that model as a
  card it cannot name.
- One `embed_card(card_id)` serves the `card_id` slot of every token and
  `cand_card`: the id embedding plus a projection of the card's feature row.
  The network projects the whole table once a forward pass and gathers rows.
- A candidate adds a separate projection of its `cand_part` row.

## Rows

An observation row has a token list and a candidate list. A trajectory row adds
the chosen candidate, the step columns and the privileged labels.

- The token list has between 1 and `MAX_TOKENS` tokens, and the candidate list
  between 1 and `MAX_CANDIDATES` candidates.
- The agent's deck tokens take at most `LIST_MAX_TOKENS` positions, and so do
  the opponent's revealed cards. The global token, the player tokens, the
  prefix tokens and the state tokens (objects and groups) share the rest of
  `MAX_TOKENS`, so the state always has at least `STATE_MAX_TOKENS` minus the
  prefix, and a wide list cannot crowd out the board.
- A list is a product limit: it has at most `LIST_MAX_TOKENS` distinct
  entries, main deck and sideboard counted apart. `lists::DeckList::new`
  rejects a wider list with `ListTooWide` and the engine's
  `new_lobby_with_lists` with `ListLobbyError::TooWide`, both before a game
  starts.
- A view too large for `MAX_TOKENS` never fails. The overflow policy runs in
  this order:
  1. Revealed cards past `LIST_MAX_TOKENS` drop, the highest `card_id` first.
     The opponent's list is a legal list, so this needs a list wider than the
     product limit.
  2. Unreferenced state tokens drop by zone, in the order library, exile,
     graveyard, command, hand, battlefield, stack. Within a zone, group tokens
     drop before object tokens, and the last in token order drops first.
  3. The global token, the player tokens, the deck tokens, the prefix tokens
     and every object a candidate, a prefix pick or another object references
     never drop.
  4. When the kept tokens still do not fit, referenced objects with no counters
     and no linked effect that encode the same fold into one group token each,
     and a reference to any of them reads that group token. Candidates that
     differ only in which of them they name then encode the same, and the
     environment merges them.
  5. A view that still does not fit fails with `StateTokenCount`. The state
     budget is `MAX_TOKENS` minus 3, the prefix, the deck tokens and the
     revealed tokens: 359 with two 75-entry lists, and 253 with both segments
     at `LIST_MAX_TOKENS`. So the error needs more distinct referenced objects
     than that.
- The global token's `dropped_tokens` holds how many objects the policy dropped:
  a dropped group counts its members. The actor counts the same number in the
  `EncoderTruncations` metric.
- A decision that does not encode never stops the actor. The game is given up:
  neither seat wins, and the episodes of both seats are dropped, so no training
  row carries a reward from it.
  - The actor counts the fault: `EncoderOverflows` for a view or point that is
    too large, `ActorBugs` for any other encode failure.
  - Evaluation records an overflow as a draw with `oracle_faults` set to 1. The
    Bradley-Terry ladder leaves that game out. The paired statistics and the
    report's K5 rule still count it as a draw.
  - Any other encode failure in evaluation is a bug, and the evaluation run
    stops with an error.
- A trajectory row has at least 2 candidates, because the environment applies a
  decision with one candidate by itself. An episode with no such decision is not
  written, and the actor counts it in `EmptyEpisodes`.
- The columns `schema.json` lists under `privileged` are labels: the two list
  hashes, the two nullable preset ids, `game_seed`, `policy_seed`, and the
  sampler provenance `opponent`, `checkpoint_id` and `policy_version`. They are
  not observation columns, and no model input may read them. In Rust the list
  labels live in `labels::PrivilegedLabels`, a type `collate` cannot take. The
  ONNX inputs are exactly the list under `onnx.inputs`, and the Rust runtime
  rejects a model with a missing or an extra input.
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
4. One group token per group, in the order `Groups` gives.
5. One deck token per entry of the agent's main deck, then per entry of its
   sideboard, then per card the opponent has revealed, each in `card_id`
   order.
6. One prefix token per earlier pick in the current action, in pick order.

## Groups

An object joins a group only when:

1. it has no counters;
2. it has no linked effect;
3. no candidate, prefix pick or other object references it.

Such an object groups by its zone:

1. A graveyard card, a face-up exile card, a face-up battlefield token that is
   neither attached to anything nor in combat, and a library card the seat sees
   with no known position, as in a search, group with every object of that zone
   that encodes the same. A group of one is a group token with `count` 1.
2. A stack object groups with the stack objects directly above and below it
   that encode the same apart from `stack_position`, such as the copies storm
   puts on the stack. A run of two or more is one group token that holds
   `stack_position` of its top member. A run of one stays an object token.

Every other object is an object token, so a candidate can point at any object
it names, for example a reanimation target, a delve card, an attacker or a
spell a counterspell targets.

A graveyard or exile group token holds `card_id`, `zone`, `owner` and `count`.
A battlefield, library or stack group holds every slot its members' object
tokens hold, and `count`, so two tapped Goblins and three untapped ones are two
groups.

Group tokens are sorted by zone code, owner (self first), `card_id`, then the
token's slots.

## Token slots

| Token | Categorical slots | Numeric slots |
|---|---|---|
| global | `token_type`, `phase`, `decision_kind`, `priority`, `active_player`, `seat` | `turn`, `turns_remaining`, `dropped_tokens` |
| player | `token_type`, `controller` | `life`, `hand_size`, `library_size`, the six `pool_*` slots, `spells_cast_this_turn`, `lands_played_this_turn`, `poison`, `energy`, `mulligans` |
| object | `token_type`, `card_id`, `zone`, `controller`, `owner`, `link`, `link_second`, `combat`, `stack_kind`, `chosen_color` | `power`, `toughness`, `damage`, `is_creature`, `is_land`, `tapped`, `summoning_sick`, `face_down`, `is_token`, `transformed`, the four `counters_*` slots, `stack_position`, `library_position` |
| group | `token_type`, `card_id`, `zone`, `owner`, and on the battlefield the object slots | `count`, and on the battlefield the object slots |
| prefix | `token_type`, `cand_kind`, `card_id`, `link`, `link_second` | `prefix_position`, `prefix_index`, `prefix_ability` |
| deck, agent | `token_type`, `card_id`, `owner` (`self`), `section` | `list_count`, and `unseen_main_count` for `main` or `available_sideboard_count` for `sideboard` |
| deck, revealed | `token_type`, `card_id`, `owner` (`opponent`) | `revealed_copies` |

Details per slot:

- `phase` is `pregame` during mulligans.
- An object's `card_id` is `<unknown>` when the observing seat cannot name it, for
  example a face-down card it does not control. A token uses its `token:` row.
- A double-faced card with its back face up (CR 712.2), such as a flipped Ajani or
  a modal double-faced card played as its land face, has the `card_id` of its front
  face, the only row the card has, and `transformed` 1.0.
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

## Deck tokens

The agent's list enters the observation card by card, and the opponent's list
never does. `rust/src/lists.rs` builds both sets of tokens.

- An agent deck token is one list entry: a card in one `section`, with
  `list_count` copies. A card in both the main deck and the sideboard has two
  tokens.
- `unseen_main_count` is the entry's copies the agent cannot see now: copies
  in the library, including ones it saw during a search or put back with
  Brainstorm or a scry, and copies in any other zone it cannot look at. A copy
  counts as seen while the agent can name it outside the library: in its hand,
  on the battlefield, on the stack, in a graveyard, in exile or in the command
  zone, unless the opponent controls it face down. A copy that goes back to the
  library is unseen again.
- `available_sideboard_count` is the entry's copies still in the sideboard. A
  copy wished into the hand, cast or moved anywhere else stays accounted for.
- Each copy counts against the section it started the game in. The
  environment records the section and the printed card of every object the
  lobby loads, before the first mulligan, so a wished sideboard copy of a card
  the main deck also plays never changes the main deck token, and a copy that
  is a copy of another card still counts as the card it was printed as.
- A spell copy and a token are not list copies, so the tally can never count
  more copies than the list holds and never stops a game.
- The tokens exist in every game for every list, sideboard included.
- A revealed token is one card the opponent has revealed, with
  `revealed_copies`, the most copies the agent has seen at one time. That is a
  lower bound on the opponent's copies, and it never counts a card twice when
  the card was hidden and seen again. Only printed cards count, by the card
  they were printed as: a token and a spell copy (a storm copy) never add to it,
  a permanent that is a copy of another card (a Vesuva copying the agent's land)
  counts as the card it was printed as, and a transformed card counts as its
  front face.

## Candidates

- `cand_kind` holds the candidate's code.
- `cand_card` holds the row a `name_card` or `creature_type` candidate names, and
  0 otherwise. A `name_card` decision has one candidate per named card table row.
- When the names of a `choose_card_name` decision number more than
  `MAX_CANDIDATES`, the decision first offers one `name_card_letter` candidate per
  next character of the names, with the character's Unicode scalar value in
  `index`, and repeats that until the names that start with the chosen
  characters fit. A name that equals the chosen characters is offered beside the
  letters. Each chosen letter is a prefix pick.
- `cand_part` holds the `card_parts.csv` row of the mode or activated ability
  the candidate picks, and 0 otherwise. See Card parts.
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
`cand_part`, then the two references with `NO_REF` first, then `cand_num` in order. Every key is
public, so the order cannot show the engine's library order. The environment
calls `encode::canonicalize` before it shows a point to a policy, so the action
index means the same candidate everywhere. Two candidates that encode the same
are one choice, and the environment merges them first, by
`encode::encode_candidates`, keeping the first it listed.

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
