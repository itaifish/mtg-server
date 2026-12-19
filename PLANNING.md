# Magic: The Gathering Server: Planning Document

## Project Overview

A Rust server that emulates the rules of Magic: The Gathering, using the Comprehensive Rules as the authoritative source.

- **Comprehensive Rules**: `MagicComprehensiveRules.txt` in the repo root (effective Feb 27, 2026).
- **Rule reference convention**: every implemented rule carries a comment with its rule number (e.g. `// CR 117.1`). Other comments are kept only for facts the code cannot show.
- **No Amazon tooling**: standard Rust ecosystem only.

### Current state

Twenty-three frozen Modern decks are implemented card for card, sideboards included. The table in "Target decks" below lists them with their sources. Any two of them play full games against each other: in the soaks (`engine/src/soak/`), over HTTP (`integration-tests/src/deck-games.integ.test.ts`) and in the browser (`frontend/e2e/`). Games can be single games or best-of-three matches with sideboarding, a play or draw choice, time banks and rematches.

## Decisions

### D1: Game Format & Player Count

- The API accepts every format (Standard, Modern, Legacy, Vintage, Commander, Pioneer, Pauper, Draft).
- Modern is the only format with deck rules (`engine/src/deck/validation.rs`): at least 60 main deck cards, at most 15 sideboard cards, at most 4 copies of a card other than a basic land, and the 54 cards in `engine/src/deck/modern_banned.rs`. A format without rules accepts any deck the loader can build.
- The store saves the format in the `games.format` column (`engine/src/deck/format.rs`). `CreateGame` checks the creator's deck against it, `JoinGame` checks the joining deck against the stored format, and `ListGames` reports it.
- The engine is written for N players, but the lobby caps a game at 2 (`MAX_PLAYERS_PER_GAME`, `server/src/handlers/lobby.rs`).

### D2: Server Architecture: Smithy-RS

- **smithy-rs** (https://github.com/smithy-lang/smithy-rs) generates the Rust server SDK from the Smithy model. smithy-typescript generates the TypeScript client.
- Transport is REST/HTTP. smithy-rs servers do not support WebSockets.
- Layout follows the smithy-rs-pokemon-service pattern: `model/`, `server/`, `build.gradle.kts`, smithy-rs as a git submodule.

### D3: Client & Interaction Model

- JSON REST API. Clients poll for game state. A poll sends the `actionCount` it holds as `knownActionCount`, and the server answers `notModified` with no state when nothing changed (`model/src/main/smithy/gameplay.smithy`).
- The server tracks priority. Clients submit actions when they hold priority or owe a decision.

### D4: Card Data

- Cards are hand-authored Rust definitions in `engine/src/cards/`, registered by name and by Scryfall oracle id (`engine/src/cards/registry.rs`).
- The `seed-cards` binary (`server/src/seed.rs`) imports Scryfall oracle cards into a Postgres `cards` table and card images into S3.
- `GetCard` reads the seeded `cards` table by exact name (`server/src/handlers/cards.rs`). `ListImplementedCards` pages through the registry. `GetCardImage` looks the oracle id up in the registry and returns a Scryfall image URL for that card's name. An oracle id the registry does not hold is used as the card name.

### D5: Persistence & Matchmaking

- Game state persists in Postgres and survives restarts.
- No matchmaking. A player creates a lobby, and others find it with `ListGames` or an invite link and join it.
- Before it lists, `ListGames` deletes every game that has not started and that nobody has changed for 30 minutes (`LOBBY_IDLE_LIMIT`, `engine/src/game/state/clock.rs`).

### D6: Spectators & Replay

- A spectator reads `GetGameState` without a player token and gets public information only. The frontend has a watch page at `/games/:gameId/watch` (`frontend/src/components/spectate/`).
- The action log is stored in `game_actions`. `engine/src/replay.rs` replays it from the starting state through the engine. The replay soaks and `mtg-admin replay-check` use it. No API exposes a replay.

### D7: Database: PostgreSQL

- PostgreSQL for all persistence. The server holds one client that reconnects when its connection dies and retries a statement once when the statement is safe to run twice (`server/src/reconnect.rs`). `/ping` checks the database with a 1 second timeout (`server/src/handlers/mod.rs`).

### D8: Determinism & RNG

- Each game has one seed. All randomness goes through a ChaCha8 RNG built from it (`rand_chacha`).
- The engine never uses another source of randomness.
- `MTG_GAME_SEED` pins the seed of every new game (`server/src/game_seed/`). Unit tests check that the same seed gives the same game (`engine/src/engine/tests_determinism.rs`).

### D9: Storage Model

- The `games` table stores the current state, the player tokens, the format and the starting state as JSONB (`server/src/store.rs`).
- Once a game has started, each save appends the action to `game_actions` in the same transaction, so the state and the log cannot drift apart. `GameStore::game_log` reads the starting state and the ordered actions.
- Each save writes the build id to `saved_by`, and the save that starts a game writes it to `started_by` (`server/src/store/saved_by.rs`). The replay check compares only games that the running build started and saved.
- A card in a stored game is either the full definition or, with `STORE_CARDS_BY_NAME=true`, the registry name and the fields that changed (`engine/src/game/card/stored_definition.rs`). The server reads both shapes. [docs/runbook.md](docs/runbook.md) has the rollout order and the rollback limit.

### D10: Card Implementation Strategy: Data-Driven + Custom Handlers

- **Three tiers**:
  1. **Data-driven**: name, cost, types, P/T, keywords, and effects composed from primitives (`DealDamage`, `DrawCards`, `GainLife`, `AddMana`).
  2. **Composable effects**: effect trees such as `Sequence`, `Conditional`, `Choose` and `ForEach`.
  3. **Extended effects**: card-specific behavior lives in `ExtendedEffect` and `ExtendedValue` (`engine/src/game/effect/extended.rs`), resolved in `engine/src/engine/actions/resolve/extended/`.
- An effect the engine cannot resolve returns `ActionError::Unimplemented`. The API reports it as a server error, and the `UnimplementedHits` alarm counts it.
- **Future: rules text parser**: port the ANTLR4 MTG grammar (https://github.com/Soothsilver/mtg-grammar, Unlicense) to a Rust `pest` parser that turns Scryfall oracle text into `Effect` nodes. Not started.

### D11: Frontend: Tauri + React + react-three-fiber

- Tauri v2 shell, React, react-three-fiber for the 3D board, zustand for state.
- React owns the lobby, the deck builder, menus and dialogs. R3F owns the board.
- The client polls with the generated API shapes. WebSocket push is not built.
- Details are in [frontend/PLANNING.md](frontend/PLANNING.md).

## Future Features (Out of Scope)

### F1: Loop Declaration System

- Players declare a loop: a sequence of actions and a repeat count (or "until condition").
- The server checks each iteration is legal and runs it N times, advancing the RNG and the action log as manual play would.
- The opponent can interrupt at any iteration.
- Needed for combos such as Splinter Twin, Thopter/Sword and Exquisite Blood plus Sanguine Bond. Not started. No deck in the pool needs it.

## Open Questions (Resolved)

### Q6: Randomness & Determinism → RESOLVED

- One deterministic RNG seed per game (ChaCha8). All shuffles, coin flips and random effects use it.

### Q7: Replay Granularity → RESOLVED

- Replay from the initial state only, with no intermediate snapshots.

### Q8: Event Sourcing vs. Dual Storage → RESOLVED

- Dual storage: the current state for fast reads, plus an append-only action log for replay. Both exist (D9).

## Architecture

```
Smithy model (model/src/main/smithy)
   │ ./gradlew assemble
   ├──> mtg-server-sdk (Rust server SDK, generated)
   └──> integration-tests/mtg-client (TypeScript client, generated)

server/src
   handlers ──> conversions ──> engine ──> game
      │                                     │
      └──> store (Postgres + cache)         └──> cards (definitions, registry)
```

### Server modules

| Module | Responsibility |
|---|---|
| `main.rs` | Startup: environment variables, database, store, router, body limit, telemetry. Listens on port 13734. |
| `handlers/` | API operations: `lobby.rs`, `gameplay.rs`, `cards.rs`, `matches.rs` and `matches/` (match view, rematch). |
| `handler_helpers/`, `handler_helpers.rs` | Load a game, check the player token, map engine errors to API errors. |
| `conversions/` | Engine types to and from API types: lobby, actions, legal actions, game state, mana. |
| `store.rs`, `store/` | Postgres `games` and `game_actions` tables, an in-memory cache (30 minute TTL, 1000 games), per-game locks, the action log and replay, matches and rematch lobbies, card data. |
| `reconnect.rs` | The Postgres client that reconnects. |
| `player_tokens/` | 256-bit per-player tokens with a constant-time compare. |
| `game_seed/` | Parses `MTG_GAME_SEED`. |
| `body_limit/`, `body_limit.rs` | 64 KiB request body limit and a 10 second body read timeout. |
| `telemetry/` | JSON logs with secrets redacted, CloudWatch embedded metrics, the active game count. |
| `admin/`, `bin/mtg-admin.rs` | The `replay-check` command. |
| `deck/` | Decklist loading, formats and the Modern rules. |
| `cards/` | Card definitions grouped by deck (`deck_*`), the registry (`registry.rs`) and the frozen decklists (`tests_decklists.rs`). |
| `engine/actions/` | Every player action: priority, land play, casting (`cast/`), activation (`activate/`), mana abilities, combat, pregame, choices (`choice/`), resolution (`resolve/`), entering the battlefield (`etb/`), legality checks (`legality/`), selectors. |
| `engine/legal_actions/` | The actions a player can take now, with legal targets and attackers. |
| `engine/triggers/` | Triggered abilities: collection, ordering, targets, modes. |
| `engine/state_based/` | State-based actions (CR 704), the legend rule and cleanup. |
| `game/state/` | `GameState`: players, zones, turn, priority, combat, damage, attachments, clocks, pending decision, event log, trackers. |
| `game/match_state/` | Best-of-three matches: decks, sideboarding, the next game. |
| `game/card/`, `game/mana/`, `game/counter/`, `game/keyword/`, `game/zone/`, `game/phases_and_steps/` | Core rules types. |
| `game/effect/` | The `Effect` tree, targets, selectors, values, token definitions and extended effects. |
| `game/ability/` | Activated, triggered, static and mana abilities, their costs, and keyword triggers. |
| `game/casting/` | Cast requests, cast ways and alternative costs. |
| `game/stack/` | Stack entries for spells and abilities (CR 405). |
| `game/event/` | Game events, trigger filters and replacement modifications. |
| `game/continuous/` | Continuous effects, the layer system, static abilities, rule-changing abilities, delayed triggers, cast records. |
| `game/replacement/` | Replacement effects on zone changes (CR 614, 616). |
| `soak/` | Bot players, the soaks, game invariants and the legal-sets check. |

## Rules systems

Each row names where the system lives. The CR numbers are the ones the code cites.

### Turn, priority and the stack

| System | Rules | Where |
|---|---|---|
| Turn structure, steps and cleanup | CR 500-514 | `game/state/turn.rs`, `game/phases_and_steps/`, `engine/state_based/cleanup.rs` |
| Priority and auto-pass modes, including "pass until" stops | CR 117 | `engine/actions/priority.rs`, `game/state/pass_until.rs` |
| The stack | CR 405 | `game/stack/`, `engine/actions/resolve.rs` |
| Ending the turn (Day's Undoing) | CR 723 | `game/effect/control.rs`, `engine/actions/priority.rs` |
| Pregame: who goes first, London mulligan | CR 103 | `engine/actions/pregame/` |
| Time banks: a player whose time runs out loses | CR 104.3a | `game/state/clock.rs` |
| Conceding | CR 104.3a | `engine/actions/concede.rs` |

### Casting and costs

| System | Rules | Where |
|---|---|---|
| Casting steps: modes, targets, costs, payment | CR 601.2 | `engine/actions/cast.rs`, `engine/actions/cast/` |
| X costs, announced or read from the payment | CR 107.3 | `engine/actions/cast/cost.rs` |
| A spell target restricted by X, listed with every mana value before X is announced and checked against the X paid (March of Otherworldly Light) | CR 107.3, 601.2b, 601.2c | `engine/legal_actions/mod.rs`, `engine/actions/cast/targets.rs` |
| Costs that depend on the targets | CR 601.2f | `engine/actions/cast/cost.rs`, `conversions/legal_actions.rs` |
| Cost increases and reductions, Trinisphere, Chalice of the Void | CR 601.2f | `game/continuous/rules.rs` |
| Phyrexian, hybrid, colorless and restricted mana | CR 107.4 | `engine/actions/cast/cost.rs`, `game/mana/` |
| Cast ways: dash, escape, evoke, warp, bestow, flashback, impending, sacrifice and pitch costs | CR 118.9, 702.109, 702.138, 702.74, 702.185, 702.103, 702.34, 702.176 | `game/casting/mod.rs`, `engine/actions/cast/ask.rs` |
| Kicker | CR 702.33 | `game/casting/mod.rs` |
| Affinity and improvise | CR 702.41, 702.126 | `game/casting/mod.rs`, `engine/actions/cast/improvise.rs` |
| Convoke: creatures tapped for generic mana or mana of their color, after the total cost is known | CR 702.51 | `engine/actions/cast/convoke.rs`, `engine/actions/cast/payment.rs` |
| Gift, as an optional additional cost with nothing to pay | CR 702.174 | `cards/deck_toolbox/spells.rs` |
| Domain: cost reductions and values that count basic land types | CR 207.2c, 601.2f | `game/continuous/layers.rs`, `engine/actions/cast/cost.rs` |
| Delve | CR 702.66 | `engine/actions/cast/delve.rs` |
| Splice onto Arcane | CR 702.47 | `engine/actions/cast/splice.rs` |
| Discard and sacrifice as costs | CR 118 | `engine/actions/cast/discard.rs`, `engine/actions/cast/sacrifice.rs` |
| Split cards and fuse | CR 709, 702.102 | `engine/actions/cast.rs`, `game/casting/mod.rs` |
| Storm, with copies that get new targets | CR 702.40 | `engine/actions/cast.rs`, `game/state/tracking.rs` |
| Copies of spells, and casting a copy from exile | CR 707.10, 707.12 | `engine/actions/etb.rs`, `engine/actions/resolve/extended/control.rs` |
| Rebound | CR 702.88 | `engine/actions/resolve/rebound.rs` |
| Plot | CR 702.170 | `engine/actions/activate.rs`, `game/continuous/rules.rs` |
| Casting from exile or a graveyard by permission, with object epochs | CR 400.7 | `game/continuous/cast_record.rs` |
| Rule-changing statics: "can't cast", "costs more", "costs less" (Orim's Chant, Voice of Victory, High Noon) | CR 601.2 | `game/continuous/rules.rs` |
| Spells that can't be cast by mana value or by {X} in the mana cost (Gaddock Teeg) | CR 101.2 | `game/continuous/rules/control.rs` |
| Mana that makes the spell it pays for uncounterable (Delighted Halfling) | CR 106.6 | `game/mana/mod.rs`, `game/state/targeting.rs` |
| "Counter unless its controller pays", with a countered spell exiled (No More Lies) | CR 118.12a, 614.1a | `engine/actions/resolve/extended/stack_objects.rs`, `engine/actions/resolve/extended/esper.rs` |
| A counterspell whose target's controller creates a token (Strix Serenade) | CR 701.6a | `engine/actions/resolve/extended/esper.rs` |
| A copy of a card in exile, cast for its costs while an ability resolves (Q, Stacking the Deck) | CR 707.12, 608.2g | `engine/actions/resolve/extended/ponza.rs` |
| "Spells you control can't be countered" and "can't cast spells from anywhere other than their hands" (Hexing Squelcher, Drannith Magistrate) | CR 101.2 | `game/continuous/rules/ponza.rs`, `game/state/targeting.rs`, `game/continuous/rules/casting.rs` |
| Mana that pays only for abilities of lands (Sunken Citadel) | CR 106.6 | `game/mana/mod.rs`, `game/state/resources.rs` |
| An alternative cost of several cards exiled from the hand on any turn (Allosaurus Rider, Nourishing Shoal), with X read from the exiled card | CR 118.9, 107.3 | `game/casting/mod.rs`, `engine/actions/cast/sacrifice.rs`, `engine/actions/legality.rs` |
| A mandatory additional cost that must be payable before the spell can be cast, and the mana value of the permanent it sacrificed (Eldritch Evolution, Neoform, Abhorrent Oculus) | CR 118.8, 601.2b | `engine/actions/legality.rs`, `engine/actions/cast.rs`, `game/continuous/cast_record.rs` |
| A spell that exiles itself as its last instruction (Eldritch Evolution) | CR 608.2n | `engine/actions/resolve/extended/allosaurus.rs` |
| Spells that can't be countered this turn, and hexproof from colors for a player and their permanents (Veil of Summer) | CR 101.2, 702.11d | `game/continuous/rules/allosaurus.rs`, `engine/actions/legality/targets.rs`, `game/state/targeting.rs` |
| A land that begins the game on the battlefield only for a player who is not the starting player, with a luck counter (Gemstone Caverns) | CR 103.6a | `engine/actions/pregame/mod.rs` |
| An activated ability with {X} in its cost, where X is the mana paid for the {X} symbol and its targets are checked against that X (Tameshi, Reality Architect) | CR 107.3, 601.2b, 601.2c, 602.2b | `engine/actions/activate.rs` |
| A cost that returns a land you control to its owner's hand (Tameshi, Reality Architect) | CR 602.2b | `game/ability/cost.rs`, `engine/actions/ability_cost.rs` |
| An alternative cost of a sacrificed nontoken creature of a color (Flare of Denial) | CR 118.9 | `game/casting/mod.rs`, `game/ability/cost.rs` |
| Offspring: an optional additional cost, and a 1/1 token copy as the creature enters. The trigger exists only if the cost was paid, and the copy uses the creature as it last existed if it has left the battlefield (Thundertrap Trainer) | CR 702.175a, 603.4, 608.2h | `cards/deck_belcher/creatures.rs`, `game/event/filter.rs`, `engine/actions/resolve/extended/belcher.rs` |
| An alternative cost that only works on the caster's turn (Mine Collapse) | CR 118.9 | `game/casting/mod.rs`, `engine/actions/legality.rs` |
| Retrace from an emblem: an instant or sorcery card cast from the graveyard with the discard of a land card as an additional cost (Wrenn and Six). A card with a printed graveyard cost, such as flashback, can be cast either way, and only the retrace cast discards | CR 702.81a, 114.4 | `game/continuous/rules/ramp.rs`, `engine/actions/cast.rs`, `engine/actions/cast/discard.rs` |

### Abilities

| System | Rules | Where |
|---|---|---|
| Activated abilities and their costs: tap, sacrifice, life, energy, counters, loyalty, exert | CR 602 | `engine/actions/activate.rs`, `engine/actions/ability_cost.rs`, `game/ability/cost.rs` |
| Mana abilities. One that sacrifices another permanent takes the tapped ones first. An ability that a mana ability triggers waits for the player's next action that is not a mana ability | CR 605, 601.2g | `engine/actions/mana_ability.rs` |
| Abilities that function in a graveyard (Cauldron Familiar) | CR 113.6 | `engine/actions/activate.rs`, `cards/deck_toolbox/creatures.rs` |
| A mana ability that adds other mana when its controller played a land this turn (River of Tears) | CR 305.1, 305.4 | `cards/deck_esper/lands.rs`, `game/event/query.rs` |
| An ability that a card in exile got from an effect, with "exile a card from your hand" as its cost (Q, Stacking the Deck) | CR 113.6, 400.7, 602.5 | `game/effect/ponza.rs`, `engine/actions/ability_cost.rs` |
| Planeswalkers and loyalty | CR 306, 606 | `game/ability/`, `cards/deck_*/planeswalkers.rs` |
| Ninjutsu | CR 702.49 | `game/state/ninjutsu.rs`, `game/ability/cost.rs` |
| Cycling | CR 702.29 | `game/ability/cost.rs`, `cards/deck_rakdos/cycling.rs` |
| Station (Extinguisher Battleship) | CR 702.184 | `cards/deck_tron.rs` |
| Triggered abilities: collection, then on the stack before the next priority | CR 603, 117.5 | `engine/triggers/mod.rs`, `engine/actions/mod.rs` |
| Ordering simultaneous triggers: the controller orders abilities from two or more sources | CR 603.3b | `engine/triggers/order.rs` |
| Modal triggered abilities: modes chosen as the ability goes on the stack, before targets | CR 700.2b, 603.3c | `engine/triggers/modes.rs` |
| Delayed triggers (dash return, mobilize sacrifice, blink returns, rebound) | CR 603.7 | `game/continuous/delayed.rs` |
| Reflexive triggers ("when you do") | CR 603.12 | `engine/actions/resolve/extended/payment.rs` |
| Ward | CR 702.21 | `game/ability/keyword_triggers.rs` |
| Ward with a life cost (Hexing Squelcher) | CR 702.21a, 118.12a | `cards/deck_ponza/creatures.rs`, `engine/actions/resolve/extended/ponza.rs` |
| Undying | CR 702.93 | `game/ability/keyword_triggers.rs`, `game/event/bind_epoch.rs` |
| "Becomes tapped" and "becomes blocked by a creature" triggers | CR 603.2e, 509.3c | `game/state/toolbox.rs`, `engine/actions/combat/mod.rs` |
| "One or more cards are put into exile from graveyards and/or the battlefield" triggers (Ketramose) | CR 603.2c, 603.6 | `game/event/filter.rs`, `cards/deck_esper/creatures.rs` |
| Proliferate | CR 701.34 | `engine/actions/resolve/extended/toolbox.rs` |
| The Ring tempts you: the emblem, the Ring-bearer and the four abilities | CR 701.54 | `game/state/toolbox.rs`, `engine/actions/resolve/extended/toolbox.rs` |
| Emblems | CR 114 | `game/state/emblems.rs` |

### Continuous effects and replacement effects

`GameState::effective_card` (`engine/src/game/continuous/layers.rs`) computes an object's characteristics after continuous effects. Effects apply in CR 613 layer order, sorted by timestamp inside a layer (CR 613.7). Counters apply in layer 7c and keyword counters in layer 6. The `Layer` enum lists layers 1 to 3, and no effect uses them yet (`engine/src/game/continuous/mod.rs`). Dependency order (CR 613.8) is not implemented. The engine reads `effective_card` for legality, combat, selectors and the API view. Blood Moon is an example: it sets nonbasic lands to Mountains in layer 4.

`EventModification` (`engine/src/game/event/mod.rs`) lists the replacements: prevent, enters tapped, enters tapped unless, enters with counters (fixed or a value), choose a card name, a number or a color as it enters, pay a cost or else (shock lands), redirect to another zone (Rest in Peace, Leyline of the Void), and replace with an effect. Zone-change replacements apply in CR 614 and 616 order (`engine/src/game/replacement/zone_change.rs`): self-replacement effects first, and each effect applies once. When two or more apply, the affected object's controller (or its owner) chooses one with a decision (CR 616.1), the game applies it and asks again for the rest (CR 616.1f) (`engine/src/engine/actions/choice/replacement.rs`). Every other step waits until that choice is made (`check_state_and_triggers`, `engine/src/engine/actions/mod.rs`).

### Permanents and objects

| System | Rules | Where |
|---|---|---|
| Double-faced cards and transform | CR 712 | `engine/actions/tests_transform.rs`, `cards/deck_*` |
| Sagas and lore counters | CR 714 | `game/state/sagas.rs`, `cards/deck_affinity/saga.rs` |
| Equipment and auras | CR 301.5, 303.4 | `game/state/attachments.rs`, `game/state/auras.rs`, `game/continuous/statics.rs` |
| Bestow: an Aura spell with one target, a creature when it resolves alone | CR 702.103 | `engine/actions/legality/bestow.rs` |
| Tokens, Treasure, amass and mobilize | CR 111, 701.47, 702.181 | `engine/actions/resolve/tokens.rs`, `engine/actions/resolve/amass.rs`, `engine/actions/resolve/extended/mobilize.rs` |
| Copies of permanents | CR 707.2 | `engine/actions/resolve/tokens.rs` |
| Flicker: a returned object is a new object, so old targets and permissions no longer find it | CR 400.7, 608.2b | `game/effect/blink.rs`, `engine/actions/resolve/extended/blink.rs`, `engine/actions/resolve.rs` |
| Counters, energy and poison | CR 122, 104.3d | `game/counter/`, `game/state/resources.rs` |
| Battles | CR 310 | `game/card/mod.rs`, `game/state/combat.rs` |
| Regenerate | CR 701.19 | `game/state/destroy.rs`, `engine/state_based/mod.rs` |
| Protection from a color or a creature type, and hexproof | CR 702.16, 702.11 | `game/state/protection.rs`, `engine/actions/legality/targets.rs` |
| Exile until a permanent leaves the battlefield | CR 610.3 | `game/state/exile_until_leaves.rs`, `engine/state_based/exile_return.rs` |
| Cards exiled with a permanent, for the ability that reads "the exiled card" (Skyclave Apparition) | CR 607.2a | `game/state/toolbox.rs` |
| Static abilities that function off the battlefield (Grist is a creature card in a library, a hand, a graveyard, exile and on the stack) | CR 113.6 | `game/continuous/layers.rs` |
| "Can't attack or block unless there are seven or more cards in exile" (Ketramose) | CR 508.1c, 509.1b | `game/continuous/statics.rs`, `engine/actions/combat/mod.rs` |
| A life total that can't change: no life gain, no life loss, no life payment except 0 (Platinum Emperion) | CR 119.7, 119.8 | `game/state/resources.rs`, `game/continuous/rules/ponza.rs` |
| A nontoken creature that enters without having been cast is exiled instead (Containment Priest) | CR 614.1a | `engine/actions/etb.rs`, `game/continuous/rules/ponza.rs` |
| Destruction that can't be regenerated (Wrath of God) | CR 701.19c | `game/state/destroy.rs` |
| Devotion to two colors, and a God that is a creature only at seven (Xenagos, God of Revels) | CR 700.5 | `game/continuous/rules/allosaurus.rs`, `game/continuous/statics.rs` |
| Manifest dread: a face-down 2/2 that turns face up for its mana cost as a special action (Abhorrent Oculus) | CR 701.40, 701.62, 708 | `game/effect/allosaurus.rs`, `engine/actions/resolve/extended/allosaurus.rs` |
| A power and toughness of a number plus a count (Allosaurus Rider) | CR 604.3, 613.4a | `game/continuous/layers.rs` |
| A card found by a search that enters with a counter (Neoform) | CR 614.1c | `engine/actions/resolve/search.rs` |
| A triggered ability that triggers only once each turn, on a noncreature permanent returned to hand, including a land face whose card is a creature card in the hand. Each zone change records whether the object was a creature as it left (Tameshi, Reality Architect) | CR 603.10a | `game/event/collect.rs`, `game/event/filter.rs`, `game/state/tracking.rs`, `game/state/zones.rs` |
| Reveal cards from the top of a library until a land card, and deal damage for the nonland cards, double for a Mountain. The controller orders the revealed cards on the bottom of the library (Goblin Charbelcher) | CR 701.20 | `engine/actions/resolve/extended/belcher.rs` |
| Change the target of a spell with a single target to this creature (Hydroelectric Specimen) | CR 115.7 | `engine/actions/resolve/extended/belcher.rs` |
| Counter a spell if its mana value is X, with X read from the exiled card (Disrupting Shoal) | CR 107.3, 118.9 | `engine/actions/resolve/extended/belcher.rs` |
| Tap all creatures a player controls, then stun counters for the energy paid (Suppression Ray) | CR 701.26a, 122.1d | `engine/actions/resolve/extended/belcher.rs` |
| A library search for an instant card or a card with flash (Waterlogged Teachings) | CR 701.23 | `game/effect/mod.rs` |
| An additional land each turn, and lands played from the graveyard (Icetill Explorer, Dryad of the Ilysian Grove) | CR 305.1, 305.2a | `game/continuous/rules/ramp.rs`, `engine/actions/legality.rs`, `engine/legal_actions/mod.rs` |
| A trigger on damage dealt to the creature, which searches for as many lands as the damage (Hexhaven Invigorator) | CR 120.1, 701.23 | `game/event/filter.rs`, `game/effect/valakut.rs`, `engine/actions/resolve/extended/valakut.rs` |
| A Mountain entering beside five others deals 3 damage, with every land a Mountain beside Dryad of the Ilysian Grove (Valakut, the Molten Pinnacle) | CR 603.4, 305.6 | `cards/deck_valakut/lands.rs` |
| Noncreature spells can't be cast from graveyards or exile, and permanent cards can't enter from graveyards (Soulless Jailer) | CR 101.2 | `game/continuous/rules/ramp.rs`, `cards/deck_valakut/sideboard.rs` |
| Suspend on a spell with a target, cast from exile as the last time counter comes off (Rift Bolt) | CR 702.62a | `cards/deck_burn/spells.rs`, `engine/actions/resolve/extended/living_end.rs` |
| Spectacle, an alternative cost listed as a cast way while an opponent has lost life this turn (Skewer the Critics). A cast stored before the cast way replays with the cost reduction it was cast with | CR 702.137a, 118.9, 601.2b | `cards/deck_burn/spells.rs`, `engine/actions/legality.rs`, `engine/actions/cast/spectacle.rs` |
| A cost that is lower by the noncombat damage dealt to opponents this turn, and a trigger that deals as much damage as a source dealt to an opponent, to a target permanent that opponent controls (Chandra's Incinerator) | CR 601.2f, 603.2, 603.3d, 608.2b, 120.2b | `game/state/tracking.rs`, `game/state/damage.rs`, `game/effect/burn.rs`, `game/effect/extended/relation.rs`, `engine/actions/resolve/extended/burn.rs` |
| Landfall as a condition: a land entered under the player's control this turn (Searing Blaze) | CR 207.2c | `game/state/tracking.rs`, `game/event/query.rs` |
| A target that the player of an earlier target must control, checked as the spell is cast and again as it resolves, and listed in the legal actions for each choice of the earlier target (Searing Blaze) | CR 115.1, 601.2c, 608.2b | `game/effect/extended/relation.rs`, `engine/actions/legality/relations.rs`, `engine/actions/legality/targets.rs`, `game/effect/burn.rs` |
| Threshold as an activation condition: seven or more cards in the graveyard (Barbarian Ring) | CR 207.2c, 602.5 | `game/event/query.rs`, `cards/deck_burn/permanents.rs` |
| A trigger that deals damage to the player who cast a spell or whose upkeep began (Eidolon of the Great Revel, Magebane Lizard, Roiling Vortex) | CR 603.2 | `game/effect/burn.rs`, `engine/actions/resolve/extended/burn.rs` |
| Players who can't gain life this turn (Roiling Vortex) | CR 119.7 | `game/state/resources.rs`, `game/state/tracking.rs` |
| The next damage a chosen source would deal to a player is prevented and dealt to the source's controller. The shield names the source as the object it was when the player chose it (Deflecting Palm) | CR 615.8, 609.7a, 400.7 | `game/state/tracking.rs`, `game/state/damage.rs`, `engine/actions/resolve/extended/burn.rs` |
| The damaged player chooses whether a damage bonus or a prevention shield applies first, when the order changes the result. Players who choose at the same time choose in APNAP order (Artist's Talent with Deflecting Palm) | CR 616.1, 101.4 | `game/replacement/damage.rs`, `engine/actions/choice/replacement.rs` |
| The defending player reveals the top card of their library and takes it if it is a land card (Goblin Guide) | CR 506.2, 701.20a | `engine/actions/resolve/extended/burn.rs` |
| A creature card returned from a graveyard to the battlefield with a counter on it (Persist) | CR 122.6a, 608.2b | `game/effect/reanimator.rs`, `engine/actions/resolve/extended/reanimator.rs` |
| An ability that triggers when its creature enters or attacks: the target opponent sacrifices a creature or planeswalker, discards a card and loses life (Archon of Cruelty) | CR 603.2, 701.21a, 608.2c, 101.3 | `cards/deck_grixis/creatures.rs` |
| Snow basic lands, which have the mana ability of their basic land type | CR 205.4g, 305.6 | `cards/deck_grixis/lands.rs` |
| A land that names a creature type as it enters, and colored mana that only a creature spell of that type can spend. Cavern of Souls also makes the spell uncounterable, and Secluded Courtyard's mana also pays for abilities of creatures of that type (Cavern of Souls, Unclaimed Territory, Secluded Courtyard) | CR 614.1c, 205.3m, 106.6 | `engine/actions/creature_type.rs`, `engine/actions/activate.rs`, `game/mana/mod.rs`, `cards/deck_eldrazi/lands.rs` |
| Colorless spells with mana value 7 or greater cost {1} less, and other colorless creatures get +1/+1 (It That Heralds the End) | CR 601.2f, 105.2c, 202.3, 613.4c | `game/continuous/rules.rs`, `cards/deck_eldrazi/creatures.rs` |
| Two kicker costs, each with a cast trigger that checks its kicker (Wastescape Battlemage) | CR 702.33b, 702.33f, 603.4 | `game/event/filter.rs`, `cards/deck_eldrazi/creatures.rs` |
| A beginning-of-combat trigger that gives haste and +X/+0, where X is the number of Eldrazi counted as it resolves (Eldrazi Linebreaker) | CR 608.2h, 702.114a | `game/effect/eldrazi.rs`, `engine/actions/resolve/extended/eldrazi.rs` |
| Reveal cards from the top of a library until an artifact card, which enters the battlefield (Madcap Experiment) | CR 701.20 | `engine/actions/resolve/extended/ponza.rs` |
| Characteristic-defining abilities that set power and toughness in every zone (Territorial Kavu, Nethergoyf, Cultivator Colossus) | CR 604.3, 613.4a | `game/continuous/layers.rs` |
| Static abilities that pick permanents by color or type after earlier layers, and domain-sized creatures | CR 613.1e, 613.1f, 604.3 | `game/continuous/layers.rs`, `cards/deck_domain/` |

The keywords in `engine/src/game/keyword/mod.rs` are: ascend, dash, deathtouch, defender, double strike, exert, first strike, fuse, flash, flying, haste, hexproof, imprint, indestructible, lifelink, menace, mobilize, prowess, reach, rebound, scry, storm, surveil, trample, transform, vigilance, protection, landwalk, ward, unblockable, "can block only creatures with flying", "can't be blocked except by N or more", "attacks each combat", undying, "can't block" and "can't attack".

### Combat and state-based actions

| System | Rules | Where |
|---|---|---|
| Declare attackers, against players and planeswalkers | CR 508 | `engine/actions/combat/` |
| Declare blockers, per defending player, with blocking restrictions | CR 509 | `game/state/blocking.rs` |
| Damage assignment among blockers, trample, first and double strike, deathtouch, lifelink | CR 510 | `engine/actions/combat/damage_assignment.rs`, `game/state/damage_division.rs` |
| Removal from combat; attackers stay attacking when their planeswalker leaves | CR 506.4 | `game/state/combat.rs` |
| Extra combat phases | CR 500.8 | `game/state/turn.rs`, `game/effect/supplemental.rs` |
| State-based actions: life, poison, lethal damage, zero toughness, legend rule, loyalty, lore counters | CR 704 | `engine/state_based/` |

### Matches

A best-of-three match ends when a player wins two games (`model/src/main/smithy/match.smithy`, `engine/src/game/match_state/`). Between games both players submit a deck for the next game with `SubmitMatchDeck`, and the chooser picks play or draw (CR 103.1) with `ChoosePlayOrDraw`. Sideboarding has a 10 minute limit (`SIDEBOARDING_TIME_LIMIT`, `engine/src/game/match_state/sideboarding.rs`). After it, a player who still owes a deck or the choice concedes the match, and the match is a draw when both owe one. `OfferRematch` pairs the players of a finished game in one lobby.

### Decision system

Some effects stop and wait for a player (`PendingDecision`, `engine/src/game/state/choice.rs`). The decision kinds are `YesNo`, `ChooseObjects` (min, max, legal players and objects, whether hidden cards are revealed, whether one can be named twice), `ChooseNumber`, `ChooseMode` and `OrderObjects`. Trigger order, modal trigger modes, replacement order, "as enters" choices, X for an unannounced X, the cost to cast with, splice cards and damage division all use these kinds.

The decision carries a serializable `Continuation`: the resolution context, the effects still to resolve, and what to do with the answer. A game saved while a player decides resumes where it stopped.

While a decision is open, the deciding player's only legal actions are `makeChoice` and `concede`. Other players can only concede. The player answers with the `makeChoice` member of `SubmitAction`. `GetGameState` and `GetLegalActions` show the pending decision only to the player who owes it.

### Legal actions

`GetLegalActions` lists the actions the player can take now, with the choices the server accepts for each one (`engine/src/engine/legal_actions/`):

- A `CAST_SPELL` or `ACTIVATE_ABILITY` action has `targetRequirements`, one entry per target, each with `legalTargets`: every player and object that can be that target now. The kind of a target does not say enough: `CREATURE` is the kind of "target creature" and of "target creature you control", and hexproof and protection remove choices.
- A card that can be cast with bestow has `bestowTarget`, the target of the bestowed Aura spell (CR 702.103a).
- `manaCost` holds the cost in CR 107.4 notation (`["{1}", "{R}"]`), and `targetCosts` the costs that only some targets give (CR 601.2f).
- A `DECLARE_ATTACKERS` action has `attackers`, the creatures that can attack now (CR 508.1a), and `attackTargets`, every player and planeswalker they can attack.

A client chooses from these lists. The greedy player of the integration tests (`integration-tests/src/greedy-player.ts`) takes every target and attacker from them, so a refused target or attacker in `deck-games.integ.test.ts` is a server bug. The legal-sets soak checks the lists against the action functions over every deck pair (`engine/src/soak/legal_sets.rs`).

### Player token auth

`CreateGame` and `JoinGame` return a `playerToken`. Every later request for that player sends it in the `x-mtg-player-token` header. `SubmitAction`, `GetLegalActions`, `SetReady`, `LeaveGame`, `SubmitMatchDeck`, `ChoosePlayOrDraw`, `ConcedeMatch` and `OfferRematch` require it. `GetGameState` and `GetMatch` accept it as optional: without a token the response holds public information only. `OfferRematch` also takes the `x-mtg-lobby-token` header, the token of the player's seat in the lobby they offer, so a player can offer only a lobby they sit in.

Tokens are 32 random bytes from the OS, stored hex-encoded in the `player_tokens` column, and compared in constant time (`server/src/player_tokens/`). The frontend keeps them in `localStorage` for 24 hours, so a player can close the browser and resume the seat (`frontend/src/api/playerTokens.ts`). A browser that blocks `localStorage` keeps tokens in memory.

### Sideboards

`CreateGame` and `JoinGame` take an optional `sideboard` of at most 15 cards. In a single game it is the set of cards outside the game that wish effects reach (Karn, the Great Creator's -2, Wish). In a match, players also swap cards with it between games.

### Limits

| Limit | Value | Where |
|---|---|---|
| Players per game | 2 | `server/src/handlers/lobby.rs` |
| Request body | 64 KiB, read within 10 seconds | `server/src/body_limit.rs` |
| Deck size | 1000 cards, 250 entries | `server/src/conversions/lobby.rs` |
| Sideboard size | 15 cards | `server/src/conversions/lobby.rs` |
| `ListGames` page | 20 by default, 100 at most | `server/src/handlers/lobby.rs` |
| `ListGames` search | 64 characters | `model/src/main/smithy/lobby.smithy` |
| `ListImplementedCards` page | 1 to 250, offset at most 10000 | `model/src/main/smithy/cards.smithy` |
| Idle lobby | deleted after 30 minutes with no change | `engine/src/game/state/clock.rs` |
| Time bank | 10, 25 or 50 minutes per player, or none | `model/src/main/smithy/gameplay.smithy` |
| Sideboarding between match games | 10 minutes | `engine/src/game/match_state/sideboarding.rs` |
| Game cache | 30 minute TTL, 1000 games | `server/src/store.rs` |
| Event log in game state | last 50 entries | `engine/src/game/state/event_log.rs` |

### API surface

| Operation | Method and path | Purpose | Player token |
|---|---|---|---|
| `Ping` | `GET /ping` | Health check, including the database | No |
| `CreateGame` | `POST /games` | Create a lobby with a format, decklist, sideboard, time bank and match length | Returns one |
| `JoinGame` | `POST /games/{gameId}/join` | Join a lobby | Returns one |
| `LeaveGame` | `POST /games/{gameId}/leave` | Leave a lobby | Required |
| `ListGames` | `GET /games` | List games, filtered by status and name, paged | No |
| `SetReady` | `POST /games/{gameId}/ready` | Mark a player ready | Required |
| `GetGameState` | `GET /games/{gameId}` | The game as one viewer may see it; `knownActionCount` makes it conditional | Optional |
| `SubmitAction` | `POST /games/{gameId}/actions` | Take an action | Required |
| `GetLegalActions` | `GET /games/{gameId}/legal-actions` | Actions the player can take now; `knownActionCount` makes it conditional | Required |
| `GetCardImage` | `GET /cards/{oracleId}/image` | Card image URL | No |
| `GetCard` | `GET /cards/lookup?name=` | Printed card data by exact name | No |
| `ListImplementedCards` | `GET /cards` | The cards the engine implements, paged | No |
| `GetMatch` | `GET /games/{gameId}/match` | The match a game belongs to: score, games, status, the caller's deck | Optional |
| `SubmitMatchDeck` | `POST /matches/{matchId}/deck` | The deck for the next game of a match | Required |
| `ChoosePlayOrDraw` | `POST /matches/{matchId}/play-order` | Play or draw for the next game | Required |
| `ConcedeMatch` | `POST /matches/{matchId}/concede` | Concede the whole match | Required |
| `OfferRematch` | `POST /games/{gameId}/rematch` | Pair the players of a finished game in one lobby | Required, plus `x-mtg-lobby-token` |

`ActionInput` members: `passPriority`, `playLand`, `castSpell`, `activateManaAbility`, `activateAbility`, `declareAttackers`, `declareBlockers`, `chooseFirstPlayer`, `keepHand`, `mulligan`, `revealOpeningHand`, `concede`, `setAutoPass`, `makeChoice`.

`CastSpellAction` carries the object, the mana payment per symbol, the targets, the mode choices, the announced `x` and the `castWay`. The cast ways are `NORMAL`, `DASH`, `ESCAPE`, `EVOKE`, `WARP`, `SACRIFICE`, `BESTOW`, `FLASHBACK`, `IMPENDING`, `PITCH` and `SPECTACLE`. Without a `castWay`, the server asks which cost to pay when the card can be cast more than one way now. `optionalCosts` announces the optional additional costs, such as kicker and offspring. The legal action lists each one that the mana pool and the mana abilities of the caster's permanents could pay on top of the rest of the cost, with the total cost (CR 601.2b, `engine/src/engine/actions/cast/optional_cost.rs`). A cost named twice is refused. Without `optionalCosts`, the server asks during the cast about the same costs. That cast pays from the mana pool and from the sources the server taps for the caster (`engine/src/engine/actions/cast/resolution_mana.rs`). A choice they cannot pay leaves the card where it was. A spell cast while a spell or ability resolves, such as the copy Isochron Scepter makes, is asked only about a cost that the mana pool and those tapped sources pay (CR 608.2g). The log names the optional costs paid on the line of the cast, such as "cast Orim's Chant with kicker", and the token offspring creates enters as "A token copy of" the creature. Plot, ninjutsu, station, cycling and loyalty abilities are `activateAbility` actions.

`MakeChoiceAction` members: `yesNo`, `chooseObjects`, `chooseNumber`, `chooseMode`, `orderObjects`.

Errors include `WriteUnconfirmedError` (503) on every operation: a write lost its reply and the row changed since, so the write may or may not have landed.

In AWS, API Gateway also requires an API key (`x-api-key`) on every route except `/ping`.

## Target decks

Each deck is frozen from one mtgtop8 or mtggoldfish list. The lists are in `frontend/src/utils/presetDecks.json`, which the server tests read through `engine/src/cards/tests_decklists.rs` and the frontend presets read through `frontend/src/utils/presetDecks.ts`. Every list has 60 main deck cards and 15 sideboard cards. Each of the 23 rows of this table is one deck.

| Deck | Source | Distinct main / sideboard | Cards in |
|---|---|---|---|
| Boros Energy | caquaa, 3-4 at MTGO Challenge 32 on 12/12/26, mtgtop8 deck 923338 | 20 / 10 | `cards/boros_energy.rs`, `cards/creatures/boros.rs`, `cards/deck_boros.rs` |
| Eldrazi Tron | Jumba, 5-8 at the same event, mtgtop8 deck 923343 | 20 / 12 | `cards/deck_tron.rs`, `cards/deck_tron/`, `cards/creatures/eldrazi.rs`, `cards/spells/` |
| Pinnacle Affinity | mtgtop8 deck 923679 | 23 / 8 | `cards/deck_affinity.rs`, `cards/deck_affinity/` |
| Rakdos Delirium | mtgtop8 deck 923565 | 21 / 9 | `cards/deck_rakdos.rs`, `cards/deck_rakdos/` |
| Azorius Control (Scepter Chant) | _BigMom_, 3-4 at MTGO Challenge 32 on 12/12/26, mtgtop8 deck 923678 | 26 / 5 | `cards/deck_control.rs`, `cards/deck_control/` |
| Izzet Prowess | Danielpena397, 5-8 at MTGO Challenge 32 on 11/12/26, mtgtop8 deck 922813 | 18 / 7 | `cards/deck_prowess.rs`, `cards/deck_prowess/` |
| Esper Blink | RespectTheCat, 1st at MTGO Challenge 32 on 11/12/26, mtgtop8 deck 922814 | 24 / 6 | `cards/deck_blink.rs`, `cards/deck_blink/` |
| Dimir Control | Daniele Fabiani, 3-4 at Winter Edition @ Gartèn San Severino Marche on 13/12/26, mtgtop8 deck 924234 | 27 / 6 | `cards/deck_dimir/` |
| Ruby Storm | 5-8 at MTGO Challenge 32 on 14/12/26, mtgtop8 deck 924454 | 22 / 7 | `cards/deck_storm/` |
| Amulet Titan | kanister, 2nd at MTGO Challenge 32 on 14/12/26, mtgtop8 deck 924449 | 25 / 9 | `cards/deck_amulet/` |
| Living End | fradev1988, 2nd at MTGO Challenge 16 on 15/12/26, mtgtop8 deck 924330 | 27 / 6 | `cards/deck_living_end/` |
| Instant Reanimator | Rvng, 1st at MTGO Challenge 32 on 14/12/26, mtgtop8 deck 924447 | 28 / 8 | `cards/deck_reanimator/` |
| Domain Zoo | Pleyboy, 2nd at MTGO Challenge 32 on 07/12/26, mtgtop8 deck 921894 | 24 / 8 | `cards/deck_domain/` |
| Chord Toolbox | Erleb666, 3-4 at Sunday Night - Aledark99 on 13/12/26, mtgtop8 deck 923567 | 25 / 13 | `cards/deck_toolbox/` |
| Esper Control | sokos13, 3-4 at MTGO Challenge 32 on 10/12/26, mtgtop8 deck 922340 | 27 / 8 | `cards/deck_esper/` |
| Boros Ponza | stefansson30952, 3-4 at MTGO Challenge 32 on 15/12/26, mtgtop8 deck 924640 | 19 / 8 | `cards/deck_ponza/` |
| Allosaurus Combo | MynameisSylar, 5-8 at MTGO Challenge 16 on 15/12/26, mtgtop8 deck 924328 | 28 / 7 | `cards/deck_allosaurus/` |
| Landless Belcher | Felipe Alves, 5-8 at Final @ LigaFest 2026 (São Paulo, Brazil) on 13/12/26, mtgtop8 deck 923687 | 16 / 7 | `cards/deck_belcher/` |
| Gruul Valakut | Policeman10, 3-4 at Saturday Shambles - Forgotten_woods @ Endstep on 12/12/26, mtgtop8 deck 923551 | 24 / 7 | `cards/deck_valakut/` |
| Burn | quinniac, 2nd at MTGO Challenge 32 on 16/12/26, mtgtop8 deck 924748 | 21 / 7 | `cards/deck_burn/` |
| Grixis Reanimator | JPA93, 5-8 at MTGO Challenge 32 on 17/12/26, mtgtop8 deck 924938 | 22 / 10 | `cards/deck_grixis/` |
| Eldrazi Aggro | Oigres991, 5-8 at FNM Shambles - Forgotten_woods @ Endstep on 11/12/26, mtgtop8 deck 922805 | 18 / 8 | `cards/deck_eldrazi/` |
| Esper Goryo's | zbogames, 15th (4-2) at Modern Challenge 32 on 02/12/26, mtggoldfish deck 8062128 | 27 / 8 | No new card: `cards/deck_reanimator/`, `cards/deck_blink/`, `cards/deck_control/`, `cards/deck_dimir/`, `cards/deck_rakdos/`, `cards/deck_affinity/`, `cards/deck_living_end/lands.rs`, `cards/deck_boros.rs`, `cards/spells/hate.rs`, `cards/lands.rs` |

Paths are under `server/src/`.

### Card registry

`engine/src/cards/registry.rs` builds the registry from the card sets in `CARD_SETS`: every card of the decks in "Target decks", the basic lands, and starter cards that older tests use (Grizzly Bears, Llanowar Elves, Soul Warden and similar). `RETIRED` lists renamed and removed names so stored games keep loading, and it is empty. The frontend deck builder reads the card list from `ListImplementedCards` (`frontend/src/utils/registryCardNames.ts`).

## Testing

[README.md](README.md#tests) has every test command. The layers:

1. Unit tests in `server/src`, next to the code, in files named `tests*.rs`. They include samples of the soaks and replays, and one short game of each of the 276 pairings of the 23 decks.
2. Soaks in `engine/src/soak/`: seeded bot games between every deck pair, with invariants checked after each step, a replay of each log, and the legal-sets check.
3. Postgres tests, ignored unless `MTG_TEST_DATABASE_URL` names a database.
4. Integration tests over HTTP in `integration-tests/`, run by `./test-local.sh` and by the pipeline after each deploy.
5. Frontend unit tests with Vitest, and seeded browser games with Playwright in `frontend/e2e/`.
6. The load test in `integration-tests/src/load/`.

A bug found by a soak seed gets a constructed-state regression test, so the test does not depend on a seed that later rules changes would move.

## Known Gaps

- The lobby seats 2 players. The engine is written for more.
- Only Modern has deck rules.
- Paying `{S}` (snow mana) returns `Unimplemented` (`engine/src/engine/actions/cast/cost.rs`). So do some ability costs and "as enters" replacements (`engine/src/engine/actions/ability_cost.rs`, `engine/src/engine/actions/etb.rs`), and effects with no resolver.
- Layers 1 to 3 have no continuous effects, and layer dependencies (CR 613.8) are not implemented. Effects in a layer apply in timestamp order.
- A card exiled until a permanent leaves the battlefield returns with the next state-based check, before a player gets priority, and not in the middle of the effect that removed the permanent (CR 610.3).
- A mana ability that sacrifices another permanent (Gilded Goose) takes the permanent the action names in `chosenPermanent`, and without one it takes a tapped permanent first and then the oldest (`engine/src/engine/actions/mana_ability.rs`).
- An ability that a mana ability triggers (City of Brass) goes on the stack with the player's next action that is not a mana ability. The engine takes mana abilities as separate actions before a cast, so it cannot tell a land tapped for a spell (CR 601.2g) from one tapped with nothing to cast (CR 603.3). A triggered mana ability, which CR 605.4a resolves at once, would wait too. No card in the pool has one.
- Convoke pays a colored symbol of a creature's color before generic mana, and the player does not choose which mana each creature pays for. A choice of creatures that cannot all pay drops the cast (`engine/src/engine/actions/cast/convoke.rs`).
- Dewdrop Cure's legal action lists three target slots whether or not the gift is promised. A cast without the gift is refused with a third target (CR 702.174m, `engine/src/game/effect/extended/targets.rs`). Gift names no opponent, since a game has two players.
- Grist is a creature card off the battlefield for searches, Birthing Ritual, counts of creature cards, and as a spell. Imprint, Karn's wish and the blink filters read the printed card types (`engine/src/engine/actions/resolve/`).
- Cauldron Familiar's graveyard ability returns the card even if it left the graveyard and came back after the ability was activated (CR 400.7).
- Ketramose's last ability triggers once for the cards exiled during one player action. An effect that exiles a card, waits for a choice and exiles another card triggers it twice (CR 603.2c) (`engine/src/game/event/collect.rs`).
- River of Tears has two mana abilities, one for {U} and one for {B}, and only the one that matches the turn can be activated. The printed card has one ability (`engine/src/cards/deck_esper/lands.rs`).
- Sunken Citadel has ten mana abilities, two for each color, and only the two of the chosen color can be activated. The printed card has two (`engine/src/cards/deck_ponza/lands.rs`).
- The ability Q, Stacking the Deck gives is written on the exiled card's stored definition, with a condition that holds only while the card stays the object Q exiled (CR 400.7). The copy gets its targets before X is announced, so a target that depends on X reads X as 0 (`engine/src/engine/actions/resolve/extended/ponza.rs`).
- Madcap Experiment and Q, Stacking the Deck show the other player no revealed card. The game has no reveal event for cards that stay in a library (`engine/src/engine/actions/resolve/extended/ponza.rs`).
- Field of Ruin and Demolition Field let the controller of the destroyed land search first, then the controller of the ability. The lands do not enter at the same time in turn order (CR 101.4). With three or more players, Field of Ruin lets only those two players search, though its text says each player searches (`engine/src/cards/deck_ponza/lands.rs`).
- Containment Priest takes every card that enters from the stack as cast. No card in the pool puts a creature card on the stack another way (`engine/src/engine/actions/etb.rs`).
- A manifested permanent is the card with a face-down 2/2 definition, and the card returns when it leaves the battlefield. Only its controller gets the card, in `PermanentInfo.faceDownCard`, and the client shows it to that player as "Face down: <name>" (CR 708.5). An effect that removes its abilities also removes the special action that turns it face up (`engine/src/game/effect/allosaurus.rs`, `server/src/conversions/game_state.rs`, `frontend/src/utils/faceDown.ts`).
- Ureni, the Song Unending offers four target slots for "any number of target creatures and/or planeswalkers", and like Ral's -2 it splits the damage evenly among the targets, the first ones getting the remainder, in place of letting its controller divide it (CR 601.2d) (`engine/src/cards/deck_allosaurus/creatures.rs`).
- Neoform puts the +1/+1 counter on the creature right after it enters, so a replacement or static ability that reads the creature as it enters does not see the counter (CR 614.1c) (`engine/src/engine/actions/resolve/search.rs`).
- Gemstone Caverns has six mana abilities, one for {C} without a luck counter and one for each color with one. The printed card has one (`engine/src/cards/deck_allosaurus/sideboard.rs`).
- Hydroelectric Specimen can target an instant or sorcery spell with more than one target. Its trigger then leaves the targets as they are (`engine/src/cards/deck_belcher/creatures.rs`).
- A retrace cast shows in the legal actions with its mana cost only. The discard of a land card is asked during the cast (`engine/src/engine/legal_actions/mod.rs`). When the card has another graveyard cost too, the question of how to cast it names the retrace cast and its discard (`engine/src/engine/actions/cast/ask.rs`).
- Deflecting Palm offers the permanents, the spells on the stack, the sources and the object targets of the spells and abilities on the stack, the objects that the effects of those abilities name without targeting them, the sources of the delayed triggered abilities that wait to trigger and the objects that their effects name, the sources and the Palms of the shields that wait to apply, and the face-up objects in the command zone (CR 609.7a). Two kinds of object cannot be chosen: an object that only the condition of an ability names, such as the creature of "another creature", and a permanent that left the battlefield while a regeneration shield or an "exile it instead" effect waited for it. `named_by_extended` lists the effects that name an object, and an effect that is not in it names none (`engine/src/engine/actions/resolve/extended/burn.rs`).
- Each choice of the order of the effects on damage is applied before the next player chooses, though the players choose at the same time (CR 101.4). A player with two such choices gets them in the order the damage was dealt and does not choose that order (CR 101.4c). Zone changes that wait for a replacement choice are asked in the order they happened, and not in APNAP order (`engine/src/game/replacement/damage.rs`, `engine/src/game/replacement/zone_change.rs`).
- Persist puts the -1/-1 counter on the creature right after it enters, as Neoform does with its +1/+1 counter. A replacement or static ability that reads the creature as it enters does not see the counter (CR 122.6a, 614.12) (`engine/src/engine/actions/resolve/extended/reanimator.rs`).
- Archon of Cruelty's "enters or attacks" ability is two triggered abilities with the same text, one for each event (`engine/src/cards/deck_grixis/creatures.rs`).
- Cavern of Souls, Unclaimed Territory and Secluded Courtyard offer only the creature types of the creature cards their controller owns, the most common first. A player who owns no creature card is not asked, and the land's colored mana then pays for nothing (CR 205.3m, `engine/src/engine/actions/creature_type.rs`).
- Each of those lands has six mana abilities, one for {C} and one for each color. The printed card has two (`engine/src/cards/deck_eldrazi/lands.rs`).
- The API names the mana of those lands `CreatureOfChosenType` without the type, and the frontend does not know that restriction, so the client counts the mana as paying for nothing and the server decides (`server/src/conversions/mana.rs`, `frontend/src/utils/manaPayment.ts`). The chosen type shows as a counter of kind `ChosenName`.
- Devoid is not a keyword in the engine. Eldrazi Linebreaker is a colorless card definition with a red mana symbol (CR 702.114a).
- The soak bot spends chosen-type mana on spells only, never on Secluded Courtyard's creature abilities, and it spends no other restricted mana, such as Eldrazi Temple's (`engine/src/soak/mana.rs`).
- No card in the pool changes control of a permanent or phases it out, so those paths do not remove a creature from combat (CR 506.4).
- The engine has battles as attack targets, but the API cannot name one. `AttackerEntry` has no battle member (`model/src/main/smithy/gameplay.smithy`), and a battle in `attackTargets` shows as its protector with no planeswalker id (`server/src/conversions/legal_actions.rs`).
- The API has no `BATTLE` target kind: a battle target shows as `PERMANENT` (`server/src/conversions/legal_actions.rs`).
- Past in Flames gives cards flashback, but those casts are `NORMAL` casts from the graveyard. A client that sends `FLASHBACK` for them is refused, because the cast way reads only printed costs.
- Splice offers a cheaper splice card only when every set of that size is payable, and checks at most 12 candidates (`engine/src/engine/actions/cast/splice.rs`). Desperate Ritual is the only splice card in the pool.
- The API has no "fewest targets" field, so a client shows every target slot of an ability with a variable number of targets (Ral's -2).
- No API exposes a replay of a game.
- Clients poll. There is no WebSocket push.
- Finished games stay in `games` and `game_actions`. Only idle lobbies are deleted.
- The NLB ingress change (VPC CIDR only) has not been checked against a deployed stage, and no procedure in [docs/runbook.md](docs/runbook.md) has been run against one.
- `STORE_CARDS_BY_NAME` is not set on any stage (`infra/lib/infra-stack.ts`), so every stage writes the embedded shape.

## What remains

- Set `STORE_CARDS_BY_NAME: 'true'` on test and beta once the build that reads both shapes runs on every task, following the runbook.
- Run the restore and replay-check procedure on `test` as a rehearsal.
- Run the load test against `test` (200 games for 30 minutes with no 5xx, per `integration-tests/src/load/README.md`).
- Add gamma and prod to the pipeline (the last section of [docs/runbook.md](docs/runbook.md)).
- Close the rules gaps above as new decks need them.

## Progress Log

- **2026-03-22**: Project initiated. Decisions D1-D5 finalized. Architecture drafted. Implementation phases defined.
- **2026-03-22**: Decisions D6 (spectators/replay) and D7 (PostgreSQL) finalized. Open questions Q6-Q8 on determinism approach documented.
- **2026-03-22**: Q6-Q8 resolved: deterministic RNG seed (ChaCha8), replay from scratch (no snapshots), dual storage (current state + action log). D8, D9 added. Future feature F1 (loop declaration for infinite combos) documented.
- **2026-03-22**: Phase 1 complete. Project scaffolded at `/Users/ifish/workplace/mtg-server`. smithy-rs git submodule (release-2026-03-16), Gradle codegen pipeline working, Smithy model with Ping/CreateGame/JoinGame/GetGameState operations, server compiles and serves all endpoints. Stub handlers return placeholder data.
- **2026-03-22**: Card seeding infrastructure added. `seed-cards` binary fetches Scryfall oracle_cards bulk data (~37k cards), downloads normal-size images to a private S3 bucket, and upserts card data into PostgreSQL `cards` table (indexed columns + full Scryfall JSON). CDK stack updated with S3 bucket (private, encrypted, service-only read/write). Added `tokio-postgres`, `aws-sdk-s3`, `reqwest`, `serde_json` dependencies. DB connection helper parses Secrets Manager JSON or plain connection string for local dev.
- **2026-03-23**: CI/CD pipeline fixes. Dockerfile switched from Docker Hub base images to ECR Public Gallery mirrors (`public.ecr.aws/docker/library/...`) to avoid 429 rate limits in CodeBuild. Pipeline synth step updated to shallow-clone the pinned smithy-rs tag (read from `.gitmodules` `branch` field) and run `./gradlew assemble` before `cdk synth`, since generated `mtg-server-sdk/src/` files are gitignored and unavailable in pipeline checkouts. `.gitmodules` is now the single source of truth for the smithy-rs version.
- **2026-03-23**: API Gateway + auth + integration tests. ALB switched to internal (`publicLoadBalancer: false`). API Gateway REST API added with VPC Link through an NLB in front of the ALB (REST API VpcLink requires NLB). `/ping` is open (no API key); all other routes (`/{proxy+}`) require an API key via `x-api-key` header. Two API keys per stage: one for general use, one for integration tests. Usage plan with throttling (20 req/s dev, 100 req/s prod). Smithy TypeScript client codegen added (`typescript-client-codegen` plugin, `smithy-typescript-codegen:0.47.0` + `smithy-aws-typescript-codegen:0.47.0`). Generated TS client output to `integration-tests/mtg-client/` via Gradle copy task. Integration test project (`integration-tests/`) uses generated Smithy TS client with Jest. Pipeline runs integ tests as a post-deploy step for each stage, retrieving the integ test API key at runtime.
- **2026-03-23**: Rust codebase refactored. Split `card.rs` into `card/`, `mana/`, `counter/` modules. Split `state.rs` into `state/`, `phases_and_steps/`, `action/` modules. Each module sits in a directory with `mod.rs` + `tests.rs`. Added `Phase::next()` for turn progression. 53 unit tests across all game modules.
- **2026-03-23**: Game engine and persistence. Added `GameStore` (in-memory `RwLock<HashMap>` cache backed by Postgres `games` table with JSONB state). ALB sticky sessions (1hr cookie) keep players on the same server; DB is fallback on cache miss. Handlers wired to real game state via `Extension<Arc<GameStore>>`. Added `engine/` module: `actions/` (pass_priority, play_land, concede + `can_play_at_sorcery_speed` helper), `legal_actions/` (computes legal actions per player, early-returns for non-priority players), `state_based/` (CR 704 loop: life ≤ 0, poison ≥ 10, game over). Added `SubmitAction` and `GetLegalActions` to Smithy model with `ActionInput` union, `IllegalActionError`. Domain-to-SDK conversions via `From`/`Into` impls in `conversions.rs`. Handler helpers extracted to `handler_helpers.rs` with generic `get_game` + turbofish pattern. Player elimination removes all owned objects (CR 800.4a). `advance_turn` skips eliminated players. Dependencies added: `rand`, `anyhow`, `thiserror`. All `Box<dyn Error>` replaced with `anyhow::Error`.
- **2026-03-23**: Ability system and mana pool. Added `game/ability/` module with `Ability` struct (costs, effect, `is_mana_ability` flag). `AbilityCost` enum: TapSelf, Mana, SacrificeSelf, Sacrifice, Exile, PayLife, Discard. `AbilityEffect` enum: AddMana, DealDamage, DrawCards, GainLife, Custom (named handler for complex card-specific effects). CR 305.6 intrinsic land abilities: `intrinsic_land_ability()` maps basic land subtypes (Plains/Island/Swamp/Mountain/Forest) to tap-for-mana abilities. `all_abilities()` merges explicit card abilities with intrinsic ones. Added `abilities: Vec<Ability>` to `CardDefinition`, `mana_pool: Vec<ManaType>` to `Player`. Added `Player::new()` constructor with defaults. 60 unit tests passing.
- **2026-03-24**: Deployment fixes. Dockerfile runtime image switched from `bookworm-slim` to `rust:1.94-slim` (same as builder) to fix glibc 2.38 mismatch. Switched from `rustls` to `native-tls` (`postgres-native-tls`) for RDS TLS: uses system OpenSSL/CA store. Downloaded AWS RDS CA bundle into Docker image via `update-ca-certificates` to resolve "self-signed certificate in certificate chain" error. Added ECS deployment circuit breaker with rollback for faster failure detection. Added `dev.sh` script (auto-detects finch/docker) for local development.
- **2026-03-26**: Mana system. Redesigned mana pool: `ManaPool` has typed slots per color (white/blue/black/red/green/colorless), each with `unrestricted: u32` and `restricted: Vec<RestrictedMana>`. `ManaRestriction` enum (starting with `CreatureSpell` for cards like Ancient Ziggurat). `ManaProduction` struct describes ability output (type, amount, optional restriction) with `::new()` shorthand for unrestricted. `ManaPayment` removed from action log (TODO: design full payment model for hybrid/phyrexian costs). `GameState` helpers: `add_mana`, `add_mana_restricted`, `empty_mana_pools`, `get_player`/`get_player_mut`, `deal_damage_to_player`, `draw_card`, `gain_life`, `send_to_graveyard`, `battlefield_of_type`: all wrapped as helpers for future replacement effect and triggered ability hooks. `From<Color> for ManaType` impl. `SymbolPayment` + `ManaPool::try_pay` for explicit mana payment with per-symbol validation (colored, generic, hybrid, phyrexian). Engine: `activate_mana_ability` action validates costs (tap check, summoning sickness TODO), pays costs, resolves `AddMana` effect. `cast_spell` action validates timing (sorcery/instant speed), pays mana via `try_pay`, resolves immediately (permanents to battlefield, spells to graveyard). Phase transitions now empty mana pools. `pass_priority` only advances phase when stack is empty and active player passes. `GameState::new()` constructor. `CardType::is_permanent()` helper. Combat: `declare_attackers`, `declare_blockers`, `resolve_combat_damage` in `engine/actions/combat/`. `CombatState`, `AttackerInfo`, `BlockerInfo`, `AttackTarget` on `GameState`. Lethal damage SBA (CR 704.5f/g) sends creatures with damage ≥ toughness or toughness ≤ 0 to graveyard. 77 unit tests passing.
- **2026-03-26**: Card registry. Added `cards/` module with `LazyLock<HashMap>` registry mapping card names to `CardDefinition`. Builder helpers: `basic_land`, `vanilla` (creature), `mana_dork`. Initial set: 5 basic lands, 2 mana dorks (Llanowar Elves, Elvish Mystic), 11 vanilla creatures across all colors (Savannah Lions, Grizzly Bears, Hill Giant, Craw Wurm, etc.). Mana symbol shorthands (W/U/B/R/G/M1-M4). Decision D10 added: three-tier card implementation strategy (data-driven → composable effects → custom handlers). 81 unit tests passing.
- **2026-03-26**: Pregame flow and deck loading. Smithy model split into `main.smithy` (service + shared types), `lobby.smithy` (CreateGame, JoinGame, SetReady), `gameplay.smithy` (GetGameState, SubmitAction, GetLegalActions). Added `SetReady` operation: players toggle ready; when all ready, random player chosen to pick who goes first. `GameStatus` expanded: `WaitingForPlayers → ChoosingPlayOrder → ResolvingMulligans → InProgress → Finished`. `Player.pregame: PregameInfo` (ready, mulligan_count, has_kept). `GameState.play_order_chooser`. `ChaCha8Rng` stored directly on `GameState` (serializable via `serde1` feature). `deck/loader` creates `CardInstance`s from decklist, shuffles with game RNG. `CardInstance::new()` constructor. `From<&DecklistEntry> for DeckEntry` conversion. Pregame engine actions: `choose_first_player` (rotates turn order, draws 7), `mulligan` (London mulligan: shuffle back, draw 7), `keep_hand` (put N cards on bottom, game starts when all keep). All wired into `submit_action` handler via `ActionInput` union. Integration test helpers extracted to `test-helpers.ts` (shared client creation, API key middleware). Full game integration test: create → join → ready → choose first → keep → pass priority → concede. `test-local.sh` script: starts Postgres, builds server, runs integration tests, cleans up. 89 Rust unit tests + 11 integration tests passing.
- **2026-04-04**: Priority system and stack. Refactored turn order: `starting_turn_order` (immutable) and `living_turn_order` (updated on elimination) replace old index-based `turn_order`. Priority now passes around the table: `priority_index` into `living_turn_order`, `players_passed: HashSet<PlayerId>` tracks the passing round. `priority_player()` is the single source of truth; `has_priority()` delegates to it. `reset_priority_to_active()` clears the round after any action. `pass_priority_to_next()` returns true when all living players have passed. `advance_phase()` helper on `GameState`: empties mana pools, advances phase or turn, resets priority (single place for this logic). Stack: `cast_spell` now moves spells to the stack instead of resolving immediately. `pass_priority` resolves top of stack via `resolve_top_of_stack()` when all pass with non-empty stack (permanents → battlefield, non-permanents → graveyard). TODO: abilities on the stack, spell effects before graveyard. SBAs now call `eliminate_player` (which updates `living_turn_order`) instead of just setting `has_lost`. Auto-pass priority: `holdPriority` boolean on `SubmitActionInput` (defaults false). After any action except `passPriority`, the player auto-passes unless holding. `generate_sdk.sh` script added. 89 Rust unit tests + 11 integration tests passing.
- **2026-04-05**: Effect DSL and stack targets. Replaced flat `AbilityEffect` enum with composable `Effect` DSL in `game/effect/`. Effect nodes: DealDamage, GainLife, LoseLife (distinct from damage per CR 119.3a), DrawCards, Discard, Mill, AddMana, Destroy, Exile, Bounce, Tap, Untap, AddCounters, RemoveCounters, ModifyPowerToughness, Counter, Sequence, ForEach, Conditional, Choose, Custom. `Value` (Constant, XValue, Count), `TargetSpec` (Chosen, Source, Each), `PlayerSpec` (Controller, Opponent, TargetPlayer, Each), `Selector`/`Filter`/`Condition` for queries. `AbilityEffect` now: `AddMana` (mana abilities) or `Effect(Effect)` (everything else). `Stack` promoted to a struct in `game/stack/` with `push`, `pop`, `contains`, `remove`, `top`, `is_empty`. `StackEntry` holds object_id, controller, targets (`Vec<SpellTarget>`), mode_choices. `GameState.push_to_stack()` replaces `move_object(Stack)`. `resolve_effect` walks the DSL tree; `eval_value`, `get_referenced_targets`, `get_referenced_players` resolve specs to concrete values. All actions wired to API: castSpell (with mana payment + targets), activateManaAbility, declareAttackers, declareBlockers. Smithy model updated with full action types. Card registry: Lightning Bolt, Healing Salve, Divination using DSL. Keywords system: `Keyword` enum, `HashMap<Keyword, u32>` on both `CardDefinition` and `CardInstance`, `is_summoning_sick()` checks haste. `CardDefinition` derives `Default`. Untap/draw/cleanup steps automated. `generate_sdk.sh` script. Auto-pass priority via `holdPriority` flag. 89 unit tests + 11 integration tests passing.
- **2026-04-05**: Triggered abilities and event system. Added `game/event/` module with composable trigger system: `TriggerEvent` (EntersZone, LeavesZone, ZoneTransition, DamageDealt, LifeGained, SpellCast, etc.) + `TriggerFilter` (ObjectMatches, ControlledBy, IsSelf, PlayerIs, IsCombatDamage, DamageTargetIsPlayer, Not). `Not(Box<TriggerFilter>)` enables "another creature" via `Not(IsSelf)`. `card_matches_filters` checks card types, subtypes, colors, power, toughness, mana value. `TriggeredAbility` on `CardDefinition` keyed by zone (`HashMap<ZoneType, Vec<TriggeredAbility>>`): supports triggers from non-battlefield zones (e.g., Ovalchase Daredevil). Unified `ZoneType`: removed duplicate `ZoneRef`. `GameState.emit_event()` scans battlefield and graveyard objects for matching triggers, collects `PendingTrigger`s. Events emitted from all state helpers: `move_object` (ZoneChange), `deal_damage_to_player` (LifeLost), `draw_card` (CardDrawn), `gain_life` (LifeGained). `StackEntry` refactored: `StackEntryKind::Spell` (card moves to stack) vs `StackEntryKind::Ability` (source stays, effect on stack). `resolve_top_of_stack` handles both. `engine/triggers/` module: `process_pending_triggers` groups by controller in APNAP order, auto-orders identical triggers (e.g., two Soul Wardens), puts on stack. `check_state_and_triggers` helper runs SBAs then trigger processing after every action. `AddCounters` effect implemented. Cards: Soul Warden ("whenever another creature ETBs, gain 1 life"), Ajani's Pridemate ("whenever you gain life, +1/+1 counter"). Cascading triggers verified: creature ETB → Soul Warden triggers → gain life → Pridemate triggers. `GetGameStateOutput` expanded: `priorityPlayerId`, `activePlayerId`, `playOrderChooserId`, `battlefield` with full `PermanentInfo` (power, toughness, effective P/T, tapped, summoning sick, damage marked, counters, keywords). `TryFrom<&CardInstance> for PermanentInfo`. Integration test: Soul Warden deck casts creatures over 30 turns, verifies life gain above 20 from triggers. `generate_sdk.sh` script. 101 Rust unit tests + 10 integration tests passing.
- **2026-04-05**: Card images and oracle IDs. Added `oracle_id: String` to `CardDefinition` with Scryfall oracle IDs for all 23 registry cards (looked up via Scryfall API). Renamed "Grey Ogre" → "Gray Ogre" to match Scryfall. Added `GetCardImage` operation: returns Scryfall image URL by oracle ID (temporary; will serve from S3 once seed pipeline runs). Added `hand` to `GetGameStateOutput`: returns cards in the requesting player's hand (filtered by `perspectivePlayerId`, opponents can't see your hand). `CardInfo` includes objectId, name, oracleId, cardTypes, manaCost, manaValue. Added `PermanentInfo` with full battlefield state. `LeaveGame` and `ListGames` operations with DB-backed pagination, search, and status filtering. Games table schema expanded with indexed columns (name, status, player_count, format, created_at). Stale game handling: auto-delete on get, skip on list. TODO: run `seed-cards` binary as ECS task to populate S3 bucket with card images and cards table from Scryfall bulk data.
- **2026-04-08**: Auto-pass improvements. `engine::actions::set_auto_pass` now immediately passes priority if the player has it and should auto-pass. `process_auto_passes` clears auto-pass for the priority player when their stop condition is met (other players clear naturally when they next receive priority). `UntilStackOrTurn { set_on_turn }` detects turn changes. Cleanup step skips priority unless triggers are pending (CR 514.3). Reverted pregame `LegalAction` variants (ChooseFirstPlayer, KeepHand, Mulligan): pregame info is available through `GetGameState` instead. 5 new auto-pass unit tests. `StackEntryKind::Ability` now carries `description: String` for human-readable ability text; `StackEntryInfo` in Smithy model has `abilityText` field. 106 Rust unit tests passing.
- **2026-12-15**: Both frozen decks (Boros Energy, Eldrazi Tron) implemented with sideboards, and a full game plays over HTTP and in the browser UI. Added the decision system, the layer system, replacement effects, player tokens, `MTG_GAME_SEED` and a GitHub Actions CI workflow. Clippy runs clean with `-D warnings`. This document was rewritten to match the code.
- **2026-12-16**: Nine decks playable: Pinnacle Affinity, Rakdos Delirium, Azorius Control, Izzet Prowess, Esper Blink, Dimir Control and Ruby Storm joined Boros Energy and Eldrazi Tron. Added best-of-three matches, rematches, time banks, conditional polls, legal targets and attackers on legal actions, the cast way on the cast request, the soaks and the legal-sets check, the replay check CLI, and stored cards by name behind `STORE_CARDS_BY_NAME`. This document was rewritten to match the code. `PROGRESS.md` holds the dated log of each merge.
