# Magic: The Gathering Server: Planning Document

## Project Overview

A Rust server that emulates the rules of Magic: The Gathering, using the Comprehensive Rules as the authoritative source.

- **Comprehensive Rules**: `MagicComprehensiveRules.txt` in the repo root (effective Feb 27, 2026).
- **Rule reference convention**: every implemented rule carries a comment with its rule number (e.g. `// CR 117.1`). Other comments are kept only for facts the code cannot show.
- **No Amazon tooling**: standard Rust ecosystem only.

### Current state

Two frozen Modern decks, Boros Energy and Eldrazi Tron, are implemented card for card, sideboards included. Both play full games against each other in unit tests and over HTTP. The browser UI plays the same matchup end to end.

## Decisions

### D1: Game Format & Player Count

- The API accepts every format (Standard, Modern, Legacy, Vintage, Commander, Pioneer, Pauper, Draft).
- Modern is the only format with deck rules today (`server/src/deck/format.rs`). `CreateGame` checks the creator's deck against the chosen format. A joining player's deck is checked against Standard, and `ListGames` reports Standard for every game, because the store does not save the game's format.
- The engine is written for N players, but the lobby caps a game at 2 (`MAX_PLAYERS_PER_GAME`, `server/src/handlers/lobby.rs`).

### D2: Server Architecture: Smithy-RS

- **smithy-rs** (https://github.com/smithy-lang/smithy-rs) generates the Rust server SDK from the Smithy model. smithy-typescript generates the TypeScript client.
- Transport is REST/HTTP. smithy-rs servers do not support WebSockets.
- Layout follows the smithy-rs-pokemon-service pattern: `model/`, `server/`, `build.gradle.kts`, smithy-rs as a git submodule.

### D3: Client & Interaction Model

- JSON REST API. Clients poll for game state.
- The server tracks priority. Clients submit actions when they hold priority or owe a decision.

### D4: Card Data

- Cards are hand-authored Rust definitions in `server/src/cards/`, registered by name and by Scryfall oracle id.
- The `seed-cards` binary (`server/src/seed.rs`) imports Scryfall oracle cards into a Postgres `cards` table and card images into S3.
- `GetCardImage` does not read the `cards` table. It looks the oracle id up in the in-code registry and returns a Scryfall image URL for that card's name (`server/src/handlers/cards.rs`). An oracle id the registry does not hold is used as the card name.

### D5: Persistence & Matchmaking

- Game state persists in Postgres and survives restarts.
- No matchmaking. A player creates a lobby, and others find it with `ListGames` and join it.

### D6: Spectators & Replay

- Planned: spectators with a chosen perspective (one player, both players, or broadcast with no hidden information).
- The action log is stored in `game_actions`, and `server/src/store/replay.rs` replays it from the starting state through the engine. Only tests call replay today; no API exposes a replay. Without a player token, `GetGameState` already returns public information only.

### D7: Database: PostgreSQL

- PostgreSQL for all persistence.

### D8: Determinism & RNG

- Each game has one seed. All randomness goes through a ChaCha8 RNG built from it (`rand_chacha`).
- The engine never uses another source of randomness.
- `MTG_GAME_SEED` pins the seed of every new game (`server/src/game_seed/`). Unit tests check that the same seed gives the same game (`server/src/engine/tests_determinism.rs`).

### D9: Storage Model

- The `games` table stores the current state, the player tokens and the starting state as JSONB (`server/src/store.rs`).
- Once a game has started, each save appends the action to `game_actions` in the same transaction, so the state and the log cannot drift apart. `GameStore::game_log` reads the starting state and the ordered actions.

### D10: Card Implementation Strategy: Data-Driven + Custom Handlers

- **Three tiers**:
  1. **Data-driven**: name, cost, types, P/T, keywords, and effects composed from primitives (`DealDamage`, `DrawCards`, `GainLife`, `AddMana`).
  2. **Composable effects**: effect trees such as `Sequence`, `Conditional`, `Choose` and `ForEach`.
  3. **Extended effects**: card-specific behavior lives in `ExtendedEffect` and `ExtendedValue` (`server/src/game/effect/extended.rs`), resolved in `server/src/engine/actions/resolve/extended.rs`.
- An effect the engine cannot resolve returns `ActionError::Unimplemented`, which the API reports as a generic server error.
- **Future: rules text parser**: port the ANTLR4 MTG grammar (https://github.com/Soothsilver/mtg-grammar, Unlicense) to a Rust `pest` parser that turns Scryfall oracle text into `Effect` nodes. Not started.

### D11: Frontend: Tauri + React + react-three-fiber

- Tauri v2 shell, React, react-three-fiber for the 3D board, zustand for state.
- React owns the lobby, the deck builder, menus and dialogs. R3F owns the board.
- The client polls with the generated API shapes. WebSocket push is planned and not built.
- Details are in [frontend/PLANNING.md](frontend/PLANNING.md).

## Future Features (Out of Scope)

### F1: Loop Declaration System

- Players declare a loop: a sequence of actions and a repeat count (or "until condition").
- The server checks each iteration is legal and runs it N times, advancing the RNG and the action log as manual play would.
- The opponent can interrupt at any iteration.
- Needed for combos such as Splinter Twin, Thopter/Sword and Exquisite Blood plus Sanguine Bond.

## Open Questions (Resolved)

### Q6: Randomness & Determinism → RESOLVED

- One deterministic RNG seed per game (ChaCha8). All shuffles, coin flips and random effects use it.

### Q7: Replay Granularity → RESOLVED

- Replay from the initial state only, with no intermediate snapshots. Games rarely exceed about 1000 actions.

### Q8: Event Sourcing vs. Dual Storage → RESOLVED

- Dual storage: the current state for fast reads, plus an append-only action log for replay. Only the current state exists today.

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
| `main.rs` | Startup: database, store, seed, router, body limit. Listens on port 13734. |
| `handlers/` | API operations: `lobby.rs`, `gameplay.rs`, `cards.rs`. |
| `handler_helpers/`, `handler_helpers.rs` | Load a game, check the player token, map engine errors to API errors. |
| `conversions/` | Engine types to and from API types: lobby, actions, legal actions, game state, mana. |
| `store.rs`, `store/` | Postgres `games` table, an in-memory cache (30 minute TTL, 1000 games), and per-game locks for read-modify-write. |
| `player_tokens/` | 256-bit per-player tokens with a constant-time compare. |
| `game_seed/` | Parses `MTG_GAME_SEED`. |
| `body_limit` | 64 KiB request body limit. |
| `deck/` | Loads decklists and sideboards from the card registry. |
| `cards/` | Card definitions, grouped by deck and card type, and the name and oracle id registry (`registry.rs`). |
| `engine/actions/` | Every player action: priority, land play, casting (`cast/`), activation, mana abilities, combat, pregame, choices, resolution (`resolve/`), entering the battlefield (`etb/`), legality checks (`legality/`), selectors. |
| `engine/legal_actions/` | The actions a player can take now. |
| `engine/triggers/` | Triggered abilities: collection, ordering, targets, modes. |
| `engine/state_based/` | State-based actions (CR 704). |
| `game/state/` | `GameState`: players, zones, turn, priority, combat, damage, pending decision, event log, trackers. |
| `game/card/`, `game/mana/`, `game/counter/`, `game/keyword/`, `game/zone/`, `game/phases_and_steps/` | Core rules types. |
| `game/effect/` | The `Effect` tree, targets, selectors, values and token definitions. |
| `game/ability/` | Activated, triggered, static and mana abilities and their costs. |
| `game/casting/` | Cast requests and alternative costs (dash, escape, evoke, kicker). |
| `game/stack/` | Stack entries for spells and abilities (CR 405). |
| `game/event/` | Game events, trigger filters and replacement modifications. |
| `game/continuous/` | Continuous effects, the layer system, static abilities, rule-changing abilities, delayed triggers. |
| `game/replacement/` | Replacement effects on zone changes (CR 614). |

### Decision system

Some effects stop and wait for a player (`PendingDecision`, `server/src/game/state/choice.rs`). The decision kinds are `YesNo`, `ChooseObjects` (min, max, legal targets), `ChooseNumber`, `ChooseMode` and `OrderObjects`.

The decision carries a serializable `Continuation`: the resolution context, the effects still to resolve, and what to do with the answer. A game saved while a player decides resumes where it stopped.

While a decision is open, the deciding player's only legal actions are `makeChoice` and `concede`. Other players can only concede. The player answers with the `makeChoice` member of `SubmitAction`. `GetGameState` shows the pending decision only to the player who owes it.

### Legal actions

`GetLegalActions` lists the actions the player can take now, with the choices the server accepts for each one (`server/src/engine/legal_actions/`). A `CAST_SPELL` or `ACTIVATE_ABILITY` action has `legalTargets` for each of its targets. A `DECLARE_ATTACKERS` action has `attackers`, the creatures that can attack, and `attackTargets`. A client chooses from these lists. The kind of a target does not say enough: `CREATURE` is the kind of "target creature" and of "target creature you control".

The greedy player of the integration tests (`integration-tests/src/greedy-player.ts`) takes every target and attacker from these lists, so a refused target or attacker in `deck-games.integ.test.ts` is a server bug.

### Continuous effects and layers

`GameState::effective_card` (`server/src/game/continuous/layers.rs`) computes an object's characteristics after continuous effects. Effects apply in CR 613 layer order (copy, control, text, type, color, ability, then P/T 7a to 7d), sorted by timestamp inside a layer. Counters apply in layer 7c and keyword counters in layer 6.

The engine reads `effective_card` for legality, combat, selectors and the API view. Examples: Blood Moon sets nonbasic lands to Mountains in layer 4, and one of Captain James T. Kirk's modes gives creatures +1/+0 in layer 7c.

Rule-changing statics such as "can't cast spells", "costs more" and "costs less" live in `server/src/game/continuous/rules.rs` (Orim's Chant, Voice of Victory, High Noon, Trinisphere, Chalice of the Void).

### Replacement effects

`EventModification` (`server/src/game/event/mod.rs`) lists the replacements: prevent, enters tapped, enters tapped unless, enters with counters (fixed or X), choose a card name as it enters, pay a cost or else (shock lands), redirect to another zone (Rest in Peace), and replace with an effect.

Zone-change replacements apply in CR 614 and 616 order: self-replacement first, and each effect applies once (`server/src/game/replacement/mod.rs`). "As enters" choices open a decision before the permanent enters.

### Triggers

Triggered abilities fire from game events and go on the stack the next time a player would receive priority. The controller orders simultaneous triggers and picks targets and modes. Delayed triggers (CR 603.7, `server/src/game/continuous/delayed.rs`) cover the dash return and the mobilize sacrifice at the next end step. Reflexive triggers ("when you do") are an extended effect.

### Player token auth

`CreateGame` and `JoinGame` return a `playerToken`. Every later request for that player sends it in the `x-mtg-player-token` header. `SubmitAction`, `GetLegalActions`, `SetReady` and `LeaveGame` require it. `GetGameState` accepts it as optional: without a token the response holds public information only, and with one it adds that player's hand and pending decision.

Tokens are 32 random bytes from the OS, stored hex-encoded in the `player_tokens` column, and compared in constant time. The frontend keeps them in `localStorage` for 24 hours, so a player can close the browser and resume the seat (`frontend/src/api/playerTokens.ts`). `sessionStorage` holds only which seat each tab plays. A browser that blocks `localStorage` keeps tokens in memory.

### Sideboards

`CreateGame` and `JoinGame` take an optional `sideboard` of at most 15 cards. The sideboard is the set of cards outside the game that wish effects reach (Karn, the Great Creator's -2). There is no sideboarding between games: each game is one game.

### Limits

| Limit | Value | Where |
|---|---|---|
| Players per game | 2 | `server/src/handlers/lobby.rs` |
| Request body | 64 KiB | `server/src/body_limit.rs` |
| Deck size | 1000 cards, 250 entries | `server/src/conversions/lobby.rs` |
| Sideboard size | 15 cards | `server/src/conversions/lobby.rs` |
| Game cache | 30 minute TTL, 1000 games | `server/src/store.rs` |
| Event log in game state | last 50 entries | `server/src/game/state/event_log.rs` |

### API surface

| Operation | Method and path | Purpose | Player token |
|---|---|---|---|
| `Ping` | `GET /ping` | Health check | No |
| `CreateGame` | `POST /games` | Create a lobby with a decklist and sideboard | Returns one |
| `JoinGame` | `POST /games/{gameId}/join` | Join a lobby | Returns one |
| `LeaveGame` | `POST /games/{gameId}/leave` | Leave a lobby | Required |
| `ListGames` | `GET /games` | List lobbies, filtered by status and name, paged | No |
| `SetReady` | `POST /games/{gameId}/ready` | Mark a player ready | Required |
| `GetGameState` | `GET /games/{gameId}` | The game as one viewer may see it | Optional |
| `SubmitAction` | `POST /games/{gameId}/actions` | Take an action | Required |
| `GetLegalActions` | `GET /games/{gameId}/legal-actions` | Actions the player can take now | Required |
| `GetCardImage` | `GET /cards/{oracleId}/image` | Card image URL | No |

`ActionInput` members: `passPriority`, `playLand`, `castSpell`, `activateManaAbility`, `activateAbility`, `declareAttackers`, `declareBlockers`, `chooseFirstPlayer`, `keepHand`, `mulligan`, `revealOpeningHand`, `concede`, `setAutoPass`, `makeChoice`.

`MakeChoiceAction` members: `yesNo`, `chooseObjects`, `chooseNumber`, `chooseMode`, `orderObjects`.

In AWS, API Gateway also requires an API key (`x-api-key`) on every route except `/ping`.

## Target decks

Both decks are frozen from the same MTGO Challenge on 12/12/26. The source lists are in `~/.kiro/crew/workspace/mtg/DECKS.md`. The code copy is `server/src/cards/tests_decklists.rs`, and the frontend presets are in `frontend/src/utils/presetDecks.ts`.

### Deck A: Boros Energy (caquaa, 3-4)

Main deck (60): 4 Ajani, Nacatl Pariah, 4 Guide of Souls, 4 Ocelot Pride, 4 Ragavan, Nimble Pilferer, 4 Voice of Victory, 3 Captain James T. Kirk, 3 Seasoned Pyromancer, 4 Galvanic Discharge, 2 Lightning Bolt, 1 Thraben Charm, 1 Blood Moon, 3 Goblin Bombardment, 3 Arena of Glory, 2 Elegant Parlor, 3 Sacred Foundry, 4 Arid Mesa, 3 Flooded Strand, 4 Marsh Flats, 3 Plains, 1 Mountain.

Sideboard (15): 2 Blood Moon, 2 Sanctifier en-Vec, 1 Celestial Purge, 2 High Noon, 2 Obsidian Charmaw, 1 Prismatic Ending, 1 Rest in Peace, 2 Wrath of the Skies, 1 Wear // Tear, 1 Orim's Chant.

### Deck B: Eldrazi Tron (Jumba, 5-8)

Main deck (60): 4 Thought-Knot Seer, 3 Glaring Fleshraker, 4 Devourer of Destiny, 2 Ulamog, the Ceaseless Hunger, 4 Karn, the Great Creator, 4 Ugin, Eye of the Storms, 4 Kozilek's Command, 2 Dismember, 1 All Is Dust, 4 Expedition Map, 4 Mind Stone, 1 Chalice of the Void, 1 Trinisphere, 4 Urza's Mine, 4 Urza's Power Plant, 4 Urza's Tower, 4 Eldrazi Temple, 4 Ugin's Labyrinth, 1 Swamp, 1 Wastes.

Sideboard (15): 1 Walking Ballista, 4 Disruptor Flute, 1 The Filigree Sylex, 1 Extinguisher Battleship, 1 Grafdigger's Cage, 1 Sundering Titan, 1 Liquimetal Coating, 1 Ensnaring Bridge, 1 The Stone Brain, 1 Tormod's Crypt, 1 Torpor Orb, 1 Trinisphere.

### Card registry

The registry holds 84 cards: the 60 distinct cards of the two 75s, the other basic lands and fetch lands, and starter cards used by older tests (Grizzly Bears, Llanowar Elves, Mind Rot, Soul Warden and similar). `frontend/src/utils/registryCardNames.ts` copies the names, and a frontend test reads the Rust registry to keep the two in sync.

## Implementation Phases

### Phase 1: Project Scaffolding

- [x] Set up smithy-rs project structure (gradle, model, server crate)
- [x] Copy comprehensive rules into repo
- [x] Define initial Smithy model with basic operations
- [x] Get codegen working and a hello-world server running

### Phase 2: Core Game State

- [x] Basic game objects: Player, Card, Zone (Library, Hand, Battlefield, Graveyard, Stack, Exile, Command)
- [x] Card definitions (all mana symbol types, card types including Battle, counters)
- [x] Game state with serialization
- [x] Basic persistence (save and load game state in PostgreSQL)
- [x] CDK infrastructure: VPC, RDS, ECS Fargate behind ALB, Secrets Manager, S3 for card images
- [x] Dockerfile for the Rust server

### Phase 3: Turn Structure & Priority

- [x] Turn phases and steps (CR 500-514)
- [x] Priority (CR 117) with auto-pass modes
- [x] The stack (CR 405): spells and abilities resolve when all players pass

### Phase 4: Basic Card Types & Actions

- [x] Land playing (CR 305)
- [x] Creature casting (CR 302) through the stack
- [x] Instant and sorcery casting (CR 303, 304)
- [x] Artifacts and enchantments (CR 301, 306)
- [x] Planeswalkers and loyalty abilities (CR 306, 606)
- [x] Double-faced cards and transform (CR 712), split cards (CR 709) and fuse (CR 702.102)

### Phase 5: Combat

- [x] Declare attackers (CR 508), including planeswalker and battle targets
- [x] Declare blockers (CR 509), per defending player
- [x] Combat damage (CR 510), with the attacker's damage assignment among blockers
- [x] First strike, double strike, trample, deathtouch, lifelink

### Phase 6: State-Based Actions & Win Conditions

- [x] State-based actions (CR 704): life, poison, lethal damage, zero toughness, legend rule, loyalty
- [x] Win and loss conditions (CR 104)
- [x] Life totals (CR 119) and damage (CR 120)
- [x] Discard to maximum hand size at cleanup (CR 514.1)

### Phase 7: Mana System

- [x] Mana pool with restricted mana (Eldrazi Temple)
- [x] Mana abilities, including Urza lands and choice-of-color lands
- [x] Paying costs (CR 118, 202): generic, colored, colorless, hybrid, Phyrexian, X
- [ ] Snow mana payment (returns `Unimplemented`)

### Phase 8: Lobby & Multiplayer

- [x] Lobby creation, joining, leaving, listing and ready state
- [x] Pregame: choosing the first player, mulligans, opening-hand reveals
- [x] Hidden information: each player sees only what they should (player tokens)
- [ ] More than 2 players per game (the lobby caps games at 2)

### Phase 9: Card Database & Scryfall Integration

- [x] Card data schema (`cards` table with indexed columns and the full Scryfall JSON)
- [x] Scryfall bulk import (`seed-cards` binary)
- [x] S3 bucket for card images
- [ ] Card legality for every format (Modern has deck rules today)

### Phase 10: Two Decks Playable End to End

- [x] Energy, tokens (including Treasure and copies), library search, fetch lands, scry and surveil
- [x] Activated abilities with sacrifice, life, energy and loyalty costs
- [x] Modal spells, X spells, alternative and additional costs (dash, escape, evoke, kicker)
- [x] Decision system for choices during resolution
- [x] Continuous effects with the layer system, and rule-changing statics
- [x] Replacement effects, including "as enters" choices
- [x] Delayed and reflexive triggers, modal triggered abilities
- [x] Every Boros Energy and Eldrazi Tron card, sideboards included
- [x] A full Boros vs Tron game over HTTP (`integration-tests/src/boros-tron.integ.test.ts`)
- [x] A per-card oracle audit with interaction tests (`server/src/cards/tests_audit_*.rs`)
- [x] GitHub Actions CI on every branch (`.github/workflows/ci.yml`)

## Known Gaps

- The action log is stored, but replay is only exercised by tests and no API exposes it (D6, D9). Spectators are not built.
- Only Modern has deck rules. A joining player's deck is checked against Standard, and the store reports every game as Standard, because the format is not saved.
- Abandoned games are never deleted from `games` or `game_actions`.
- The server holds one Postgres connection and does not reconnect. `/ping` does not touch the database, so after a dropped connection every request fails while ALB and NLB health checks stay green.
- Games are capped at 2 players.
- Snow mana and some costs and replacement modifications return `Unimplemented` (`server/src/engine/actions/ability_cost.rs`, `cast/cost.rs`, `etb.rs`). Effects the engine has no resolver for also return `Unimplemented`.
- Clients poll. There is no WebSocket push.
- No soak runner: long runs of seeded games are done by repeating `./test-local.sh` with different `MTG_GAME_SEED` values.
- The NLB ingress change (VPC CIDR only) has not been checked against a deployed stage.
- The frontend card name list is a static copy of the registry, kept in sync by a test rather than served by the API.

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
