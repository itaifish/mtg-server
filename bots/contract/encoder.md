# Observation encoding, version 1

This file and `schema.json` define how the encoder turns one `PublicView` and one
`DecisionPoint` into one observation row. `ENCODER_VERSION` is the lowercase hex
SHA-256 of the 64 bytes `sha256(encoder.md) || sha256(schema.json)`, so any edit
to either file changes it. The learner rejects a trajectory shard whose
`encoder_version` differs from the version it was built with.

Every name in backticks below is a slot, vocabulary or constant in `schema.json`.

## Rows

An observation row has a token list, a candidate list and the acting seat's
`deck_id`. A trajectory row adds the chosen candidate and the step columns.

- The token list has between 1 and `MAX_TOKENS` tokens. The encoder fails on a
  view that needs more tokens. It never drops a token to fit.
- The candidate list holds the exact legal set of the decision point, in the
  order `DecisionPoint::candidates` gives. The list length is the mask. A
  trajectory row has at least 2 candidates, because the environment applies a
  decision with one candidate by itself.

## Values

- A categorical slot holds a vocabulary code. Code 0 means "none" in every
  vocabulary, so a slot that does not apply to a token type is 0.
- `card_id` holds the row number in `card_ids.csv`. Row 0 is padding and row 1
  is a card whose identity the seat does not know.
- `link` holds a token index, or `NO_REF` when there is no link. Index 0 is the
  global token, so `link` is the one categorical slot where 0 is a real value.
- A numeric slot holds the raw value divided by the slot's `scale`, with no
  clipping. A boolean is 1.0 or 0.0. A slot that does not apply is 0.0.
- `controller`, `owner` and `priority` are relative to the observing seat:
  `self` or `opponent`.

## Token order

1. Index 0: the global token.
2. Index 1: the observing seat's player token. Index 2: the opponent's.
3. One object token per `ObjectView`, sorted by zone code, then controller
   (self first), then handle.
4. One group token per `GroupView`, sorted by zone code, then owner (self
   first), then `card_id`.
5. One prefix token per earlier pick in the current action, in pick order.

## Token slots

| Token | Categorical slots | Numeric slots |
|---|---|---|
| global | `token_type`, `phase`, `decision_kind`, `priority`, `seat` | `turn`, `turns_remaining`, `posterior` |
| player | `token_type`, `controller` | `life`, `hand_size`, `library_size`, the six `pool_*` slots, `spells_cast_this_turn`, `lands_played_this_turn`, `poison`, `energy` |
| object | `token_type`, `card_id`, `zone`, `controller`, `owner`, `link`, `combat`, `stack_kind` | `power`, `toughness`, `damage`, `tapped`, `summoning_sick`, `face_down`, `is_token`, the four `counters_*` slots, `stack_position`, `library_position` |
| group | `token_type`, `card_id`, `zone`, `owner` | `count` |
| prefix | `token_type`, `cand_kind`, `link` | `prefix_position`, `prefix_index` |

Details per slot:

- `seat` is `play` or `draw` for the observing seat.
- `posterior` is 32 wide. Slot `k` holds the probability of the opponent list
  with `deck_id` `k` from `deck_ids.csv`. Lists outside the manifest hold 0.0.
- An object's `card_id` is `<unknown>` when the observing seat cannot name the
  card, for example a face-down card it does not control.
- `link` on an object is the token it points at: the permanent an Aura or
  Equipment is attached to, the first target of a stack object, the attacker a
  blocker blocks, or the planeswalker or battle an attacker attacks.
- `combat` is `attacking` or `blocking` on a permanent in combat.
- `stack_kind` and `stack_position` apply on the stack only. Position 0 is the
  top of the stack.
- `library_position` applies to a controller-known library card. Position 0 is
  the top card.
- `power`, `toughness` and `damage` apply to creatures on the battlefield.
- A prefix token's `cand_kind` and `prefix_index` come from the earlier pick's
  candidate: its kind and its `index` value. Its `link` is the token of the
  pick's first reference.

## Candidates

- `cand_kind` holds the candidate's `cand_kind` code.
- `cand_ref` holds two token indices. A reference to an object is that object's
  token, and a reference to a player is that player's token (1 or 2). A missing
  reference is `NO_REF`. A reference to a handle with no token is an encoder
  error.
- `cand_num` holds the four `candidates.num` slots: `index` (a mode number, an X
  or other chosen number, a division amount or an order position, raw),
  `index_scaled` (the same value divided by 20), `mana_value` (the mana value
  the candidate commits to) and `life_paid` (the life the candidate pays).

## Groups

A graveyard or face-up exile card joins the group for its (zone, owner,
`card_id`) only when it has no counters and no linked effect. Every other card
in those zones is an object token.

## Probability vectors

`prob_vectors.json` fixes how a row of logits becomes log-probabilities and an
action, so the actor, the inference service and the learner agree:

- A masked candidate gets log-probability `MASKED_LOG_PROB`.
- Legal log-probabilities are a log-softmax over the legal logits, computed in
  float64 after subtracting the maximum legal logit, then rounded to float32.
- Sampling with a uniform draw `u` in [0, 1) picks the first legal index whose
  running sum of `exp(log_prob)` in float64 exceeds `u`. When rounding leaves
  the total below `u`, it picks the last legal index.
- The greedy action is the legal index with the largest log-probability, the
  lowest index on a tie.
