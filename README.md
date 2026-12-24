# Magic: The Gathering Game Server

A Rust server that implements the rules of Magic: The Gathering. The API is defined in Smithy and the server SDK is generated with [smithy-rs](https://github.com/smithy-lang/smithy-rs). A React frontend plays games through the same API.

Twenty-three frozen Modern decks are playable card for card, sideboards included: Boros Energy, Eldrazi Tron, Pinnacle Affinity, Rakdos Delirium, Azorius Control, Izzet Prowess, Esper Blink, Dimir Control, Ruby Storm, Amulet Titan, Living End, Instant Reanimator, Domain Zoo, Chord Toolbox, Esper Control, Boros Ponza, Allosaurus Combo, Landless Belcher, Gruul Valakut, Burn, Grixis Reanimator, Eldrazi Aggro and Esper Goryo's. The deck table in [PLANNING.md](PLANNING.md#target-decks) lists them with their sources. Any two of them play full games against each other, in unit tests, over HTTP and in the browser. [PLANNING.md](PLANNING.md) also has the design, every rules system in the engine, the API and the known gaps.

## Prerequisites

- **Rust** 1.100.0. CI pins it (`.github/workflows/ci.yml`), and the Docker image builds with the same version (`Dockerfile`).
- **JDK 17+** for Smithy code generation. Check with `java -version`.
- **Node.js 20** for the frontend, the integration tests and the CDK app.
- **Docker** (or finch) for the local Postgres container. The browser tests need Docker.
- **Git** with submodule support.

## Getting started

### 1. Clone with submodules

```bash
git clone --recurse-submodules <repo-url>
cd mtg-server
```

If you already cloned without `--recurse-submodules`:

```bash
git submodule update --init
```

### 2. Generate the server SDK and the TypeScript client

The Smithy model in `model/src/main/smithy/` defines the API. Gradle builds the smithy-rs code generator from the submodule and runs it.

```bash
./gradlew assemble
```

This writes the Rust server SDK to `mtg-server-sdk/` and the TypeScript client to `integration-tests/mtg-client/`. Both are gitignored. Run it again after every model change.

### 3. Run the server

The server needs Postgres. `./dev.sh` starts a Postgres 16 container named `mtg-postgres` (or reuses it) and runs the server on `http://localhost:13734`.

```bash
./dev.sh
```

The server reads its database from `DB_SECRET` (Secrets Manager JSON, used in AWS) or `DATABASE_URL` (a libpq connection string, used locally) (`server/src/db.rs`). `dev.sh` sets:

```
DATABASE_URL="host=localhost port=5432 user=mtg_admin password=localdev dbname=mtg"
```

Other variables the server reads once at startup (`server/src/main.rs`):

| Variable | Effect |
|---|---|
| `MTG_GAME_SEED` | Pins the random seed of every new game. See "Repeatable games" below. |
| `STORE_CARDS_BY_NAME` | `true` stores registry cards by name in each game row. Unset or `false` stores the full definition. [docs/runbook.md](docs/runbook.md) has the rollout order. |
| `STAGE` | The stage name in the logs and metrics. It defaults to `local` (`server/src/telemetry/mod.rs`). |
| `RUST_LOG` | The log level. |
| `MTG_BOT_POLICY_PATH` | The path of the trained bot's `policy.onnx`. With it, the lobby offers "Play vs bot". See "Play against the bot" below. |
| `ORT_DYLIB_PATH` | The path of the ONNX Runtime library (`libonnxruntime.so`) that runs the bot's network. The Docker image sets it. |

### 4. Run the frontend

```bash
cd frontend
npm ci --legacy-peer-deps
npm run dev:local   # browser UI against the local server
```

[frontend/PLANNING.md](frontend/PLANNING.md) covers the other modes and the Tauri desktop app.

### Repeatable games

Set `MTG_GAME_SEED` to an unsigned 64-bit integer to pin the random seed of every game the server creates:

```bash
MTG_GAME_SEED=42 ./dev.sh
```

The server refuses to start when the value is not a number (`server/src/game_seed/`). With the same seed and the same decklists, two games shuffle the same way and pick the same player to choose who goes first. Leave it unset on a deployed stage: with a pinned seed every player can work out the order of every library.

### Play against the bot

The lobby's "Play vs bot" option starts a game against the Experiment 1 policy network. The person picks both decks. The network was trained only on games between Ruby Storm and Esper Goryo's, and the deck pickers mark those two.

The option is on only when the server has the network:

1. Build the server with the `trained-bot` feature. The Docker image does. A server built without it reports "This server was built without the trained bot."
2. Install ONNX Runtime 1.32.0 for the CPU and set `ORT_DYLIB_PATH` to the library. `bots/bot/scripts/onnxruntime.sh` installs it and prints the path. The Docker image has it at `/usr/local/lib/libonnxruntime.so`.
3. Set `MTG_BOT_POLICY_PATH` to the `policy.onnx` of a checkpoint. The Docker image sets it to `/models/policy.onnx`, which the build downloads from the GitHub release `bot-<checkpoint id>` and checks against the SHA-256 in the `Dockerfile`. To ship another checkpoint, publish its `policy.onnx` as a release and change `BOT_MODEL_CHECKPOINT` and `BOT_MODEL_SHA256` before the change reaches main. The image does not build until the release exists. A change to `SCHEMA_VERSION` or `ENCODER_VERSION`, or to an existing row of an id table in `bots/contract/`, needs a model that was exported after the change. Publish that model as a new release and change `BOT_MODEL_CHECKPOINT` and `BOT_MODEL_SHA256` in the same commit. CI does not catch a missing release, because CI loads only the fixture model. The deployed server refuses the old model when it starts and offers no bot, and the pipeline's integration tests then fail.

```bash
ORT_DYLIB_PATH="$(bots/bot/scripts/onnxruntime.sh)" \
MTG_BOT_POLICY_PATH=bots/bot/fixtures/parity/fixture-u00000001/policy.onnx \
cargo run --bin mtg-server --features trained-bot
```

That fixture has random weights, so it plays legal but aimless games.

The server plays the bot's seat (`server/src/bot/`). The mulligan heuristic of the soak tests plays its pregame, as in training. When the network fails or picks a candidate that is not listed, the purposeful bot of the soak tests plays that decision, and the log says so. When a decision panics, the bot concedes the game.

## Tests

The tests run in layers, from the fastest to the slowest. Run each layer from the repo root unless the command says otherwise.

| Layer | Command | What it covers |
|---|---|---|
| Server unit tests | `cargo test -p mtg-server` | Rules, cards, handlers, the store with an in-memory database, and short soaks and replays. |
| Lint and format | `cargo clippy -p mtg-server --all-targets --no-deps -- -D warnings` and `cargo fmt -p mtg-server --check` | The generated SDK is excluded from both. |
| Soaks | `cargo test --release -p mtg-server -- --ignored <test name> --nocapture` | Thousands of bot games. See "Soaks" below. |
| Postgres tests | `MTG_TEST_DATABASE_URL=... cargo test -p mtg-server -- --ignored` | The store against a real Postgres. See "Postgres tests" below. |
| Integration tests | `./test-local.sh` | The API over HTTP with the generated TypeScript client. |
| Frontend | `cd frontend && npm test && npm run lint && npm run build` | Vitest, ESLint, then `tsc` and the Vite build. |
| Browser tests | `cd frontend && npm run e2e:local` | Seeded games in Chromium with Playwright. |
| Load test | `cd integration-tests && API_URL=http://localhost:13734 npm run load` | Bot games against a running server for a fixed time. |
| Infra | `cd infra && npm test` | Jest with CDK snapshot tests. |

### Server unit tests

`cargo test -p mtg-server` runs everything that needs no database and no network. The ignored tests are the Postgres tests, the soaks, the replay soaks and the trace. The `test result:` line at the end of the run gives the number passed and the number ignored. The run takes about 42 seconds of wall time in a debug build on an idle 32-core cloud desktop. It plays at least one game of every pairing of two decks, mirrors included, so a rules bug that breaks a bot game fails here first. A debug build takes several seconds to play one bot game, so each sample plays a few games on fixed seeds:

| Sample | What it plays | Full run |
|---|---|---|
| `soak_sample_plays_every_matchup_cleanly` | One game of each of the 36 matchups of the first six decks | `soak_full_plays_every_matchup_cleanly` |
| `soak_sample_plays_every_deck_pairing_once_cleanly` | One game of each of the 276 pairings of the 23 decks, mirrors included, to turn 6. Each deck takes the first seat in 11 of its 22 games against other decks | The newer deck's soak, such as `soak_ponza_matchups_play_cleanly` |
| `sample_soak_games_replay_from_the_starting_state_and_log` | The first 400 steps of one game of each of the 36 matchups, in all three bot styles | `full_soak_games_replay_from_the_starting_state_and_log` |
| `the_target_checks_find_no_disagreement_in_sample`, `the_attack_checks_cover_each_attack_target_and_attacker` | Nine games each, checking the legal sets on one step in seven | `soak_legal_sets_match_the_action_functions` |

The legal-sets check takes seconds on some game states, so the legal-sets samples play seeds whose games a debug build checks quickly. A change to the bot or the engine can make one of those games longer. When a sample test gets slow, time it alone with `cargo test -p mtg-server -- --exact <test path> --nocapture` and move it to a seed with a shorter game.

### Soaks

The soaks are ignored tests in `engine/src/soak/`. Each plays seeded games between two bots and checks invariants after every step (`engine/src/soak/invariants.rs`). A failure prints the matchup, the seed and the bot style, so the game replays exactly. Run them in release:

Run one soak by its test name:

```bash
cargo test --release -p mtg-server -- --ignored soak_full_plays_every_matchup_cleanly --nocapture
```

| Test | Games by default |
|---|---|
| `soak_full_plays_every_matchup_cleanly` | 9000: 250 seeds of 36 matchups of the first six decks |
| `soak_rakdos_matchups_play_cleanly` | 3500 |
| `soak_control_matchups_play_cleanly` | 2700 |
| `soak_prowess_matchups_play_cleanly` | 2750 |
| `soak_blink_matchups_play_cleanly` | 3250 |
| `soak_dimir_matchups_play_cleanly` | 3000 |
| `soak_storm_matchups_play_cleanly` | 3400 |
| `soak_amulet_matchups_play_cleanly` | 2850 |
| `soak_living_end_matchups_play_cleanly` | 3150 |
| `soak_reanimator_matchups_play_cleanly` | 3450: 150 seeds of the 23 matchups with Instant Reanimator |
| `soak_domain_matchups_play_cleanly` | 3000: 120 seeds of the 25 matchups with Domain Zoo |
| `soak_toolbox_matchups_play_cleanly` | 3240: 120 seeds of the 27 matchups with Chord Toolbox |
| `soak_esper_matchups_play_cleanly` | 3480: 120 seeds of the 29 matchups with Esper Control |
| `soak_ponza_matchups_play_cleanly` | 3720: 120 seeds of the 31 matchups with Boros Ponza |
| `soak_allosaurus_matchups_play_cleanly` | 3960: 120 seeds of the 33 matchups with Allosaurus Combo |
| `soak_belcher_matchups_play_cleanly` | 4200: 120 seeds of the 35 matchups with Landless Belcher |
| `soak_valakut_matchups_play_cleanly` | 4440: 120 seeds of the 37 matchups with Gruul Valakut |
| `soak_burn_matchups_play_cleanly` | 4680: 120 seeds of the 39 matchups with Burn |
| `soak_grixis_matchups_play_cleanly` | 4920: 120 seeds of the 41 matchups with Grixis Reanimator |
| `soak_eldrazi_matchups_play_cleanly` | 5160: 120 seeds of the 43 matchups with Eldrazi Aggro |
| `soak_goryos_matchups_play_cleanly` | 5400: 120 seeds of the 45 matchups with Esper Goryo's |
| `soak_lock_matchups_play_cleanly` | 4560: 60 seeds of the 76 ordered pairs with Eldrazi Tron or Azorius Control |
| `soak_capped_games_end_when_they_are_played_on` | 2700, and it replays the games that hit the turn cap |
| `soak_one_matchup_plays_cleanly` | 250 games of the matchup the deck variables name |
| `soak_legal_sets_match_the_action_functions` | 105800: 200 seeds of all 529 ordered deck pairs, the number of decks squared |
| `soak_legal_sets_living_end_pairs_match_the_action_functions` | 1050: 50 seeds of the 21 pairs with Living End |
| `soak_legal_sets_reanimator_pairs_match_the_action_functions` | 1150: 50 seeds of the 23 pairs with Instant Reanimator |
| `soak_legal_sets_domain_pairs_match_the_action_functions` | 1000: 40 seeds of the 25 pairs with Domain Zoo |
| `soak_legal_sets_toolbox_pairs_match_the_action_functions` | 1080: 40 seeds of the 27 pairs with Chord Toolbox |
| `soak_legal_sets_esper_pairs_match_the_action_functions` | 1160: 40 seeds of the 29 pairs with Esper Control |
| `soak_legal_sets_ponza_pairs_match_the_action_functions` | 1240: 40 seeds of the 31 pairs with Boros Ponza |
| `soak_legal_sets_allosaurus_pairs_match_the_action_functions` | 1320: 40 seeds of the 33 pairs with Allosaurus Combo |
| `soak_legal_sets_belcher_pairs_match_the_action_functions` | 1400: 40 seeds of the 35 pairs with Landless Belcher |
| `soak_legal_sets_valakut_pairs_match_the_action_functions` | 1480: 40 seeds of the 37 pairs with Gruul Valakut |
| `soak_legal_sets_burn_pairs_match_the_action_functions` | 1560: 40 seeds of the 39 pairs with Burn |
| `soak_legal_sets_grixis_pairs_match_the_action_functions` | 1640: 40 seeds of the 41 pairs with Grixis Reanimator |
| `soak_legal_sets_eldrazi_pairs_match_the_action_functions` | 1720: 40 seeds of the 43 pairs with Eldrazi Aggro |
| `soak_legal_sets_goryos_pairs_match_the_action_functions` | 1800: 40 seeds of the 45 pairs with Esper Goryo's |
| `soak_trace_one_game` | One game, printed turn by turn |

The legal-sets soak checks that the server accepts every target, attacker and blocker that the legal actions list, and refuses every one they leave out (`engine/src/soak/legal_sets.rs`). Each newer deck has a soak against every deck before it; the matchup lists are in `engine/src/soak/matchup.rs`.

The replay soaks play games, then replay each action log from the starting state and compare the result with the stored state:

| Test | Games | File |
|---|---|---|
| `full_soak_games_replay_from_the_starting_state_and_log` | 1080: ten seeds of every matchup in every bot style | `server/src/store/tests_replay_soak.rs` |
| `the_blink_matchups_replay_from_the_starting_state_and_log` | 390 | `engine/src/soak/tests_soak_blink.rs` |
| `the_dimir_matchups_replay_from_the_starting_state_and_log` | 150 | `engine/src/soak/tests_soak_dimir.rs` |
| `the_storm_matchups_replay_from_the_starting_state_and_log` | 85 | `engine/src/soak/tests_soak_storm.rs` |
| `the_amulet_matchups_replay_from_the_starting_state_and_log` | 95 | `engine/src/soak/tests_soak_amulet.rs` |
| `the_living_end_matchups_replay_from_the_starting_state_and_log` | 105 | `engine/src/soak/tests_soak_living_end.rs` |
| `the_reanimator_matchups_replay_from_the_starting_state_and_log` | 115 | `engine/src/soak/tests_soak_reanimator.rs` |
| `the_domain_matchups_replay_from_the_starting_state_and_log` | 125 | `engine/src/soak/tests_soak_domain.rs` |
| `the_toolbox_matchups_replay_from_the_starting_state_and_log` | 135 | `engine/src/soak/tests_soak_toolbox.rs` |
| `the_esper_matchups_replay_from_the_starting_state_and_log` | 145 | `engine/src/soak/tests_soak_esper.rs` |
| `the_ponza_matchups_replay_from_the_starting_state_and_log` | 155 | `engine/src/soak/tests_soak_ponza.rs` |
| `the_allosaurus_matchups_replay_from_the_starting_state_and_log` | 165 | `engine/src/soak/tests_soak_allosaurus.rs` |
| `the_belcher_matchups_replay_from_the_starting_state_and_log` | 175 | `engine/src/soak/tests_soak_belcher.rs` |
| `the_valakut_matchups_replay_from_the_starting_state_and_log` | 185 | `engine/src/soak/tests_soak_valakut.rs` |
| `the_burn_matchups_replay_from_the_starting_state_and_log` | 195 | `engine/src/soak/tests_soak_burn.rs` |
| `the_grixis_matchups_replay_from_the_starting_state_and_log` | 205 | `engine/src/soak/tests_soak_grixis.rs` |
| `the_eldrazi_matchups_replay_from_the_starting_state_and_log` | 215 | `engine/src/soak/tests_soak_eldrazi.rs` |
| `the_goryos_matchups_replay_from_the_starting_state_and_log` | 225 | `engine/src/soak/tests_soak_goryos.rs` |

The soaks read these variables (`engine/src/soak/env.rs`):

| Variable | Meaning |
|---|---|
| `MTG_SOAK_SEEDS` | Seeds per matchup. Each test has a default. |
| `MTG_SOAK_FIRST_SEED` | The first seed. The default is 1, and 11 for a traced game. |
| `MTG_SOAK_STYLE` | `classic`, `extended` or `purposeful` plays every seed in that bot style. Without it the soak mixes styles. |
| `MTG_SOAK_FIRST_DECK`, `MTG_SOAK_SECOND_DECK` | The decks of a one-matchup soak or a traced game: `boros`, `tron`, `affinity`, `rakdos`, `control`, `prowess`, `blink`, `dimir`, `storm`, `amulet`, `living-end`, `reanimator`, `domain`, `toolbox`, `esper`, `ponza`, `allosaurus`, `belcher`, `valakut`, `burn`, `grixis`, `eldrazi` or `goryos` (`engine/src/soak/matchup.rs`). Both default to `control`. Any other name stops the test. |
| `MTG_SOAK_TURN_CAP` | The turn a traced game stops after. |
| `MTG_SOAK_LEGAL_SETS_PERIOD` | The legal-sets soak checks one step in this many. The default is 7. |

To replay one failing game turn by turn:

```bash
MTG_SOAK_FIRST_DECK=storm MTG_SOAK_SECOND_DECK=boros MTG_SOAK_FIRST_SEED=25 \
  cargo test --release -p mtg-server -- --ignored soak_trace_one_game --nocapture
```

### Postgres tests

61 ignored tests run the store against a real Postgres. They are marked `needs Postgres at MTG_TEST_DATABASE_URL` and live in `server/src/store/tests_postgres*.rs`, `server/src/store/tests_lost_reply.rs`, `server/src/store/tests_purge.rs`, `server/src/store/tests_format.rs`, `server/src/store/cards/tests.rs`, `server/src/store/matches/rematch/tests_postgres*.rs`, `server/src/handlers/tests_cards_api.rs` and `server/src/admin/tests_postgres*.rs`. They cover lost replies, version conflicts, reconnects, the action log, matches, rematch lobbies, the idle lobby purge and the replay check.

Start Postgres with `./dev.sh` or `./test-local.sh`, then pass one filter per file group:

```bash
MTG_TEST_DATABASE_URL="host=localhost port=5432 user=mtg_admin password=localdev dbname=mtg" \
  cargo test -p mtg-server -- --ignored \
  tests_postgres tests_lost_reply tests_purge store::tests_format store::cards tests_cards_api
```

With `--ignored`, only ignored tests run, and a test runs when its path holds any of the filters. `cargo test -p mtg-server -- --ignored` with no filter runs the Postgres tests and every soak.

### Integration tests

`./test-local.sh` starts the `mtg-postgres` container on port 5432 (or reuses it), deletes every row of `games`, builds and starts a release server on port 13734, and runs `npm test` in `integration-tests/`. It uses finch when finch can list containers and docker otherwise. It passes `MTG_GAME_SEED` to the server, so `MTG_GAME_SEED=42 ./test-local.sh` replays a run with the same shuffles. All runs share one container and one port, so run them one at a time.

The suites are in `integration-tests/src/*.integ.test.ts`. `deck-games.integ.test.ts` plays each deck in the deck table against the next one in the list with a greedy bot on both sides (`integration-tests/src/greedy-player.ts`). The bot takes every target and attacker from the legal actions, so a refused action there is a server bug. `match.integ.test.ts` and `rematch.integ.test.ts` cover best-of-three matches and rematches.

To run the suites against a deployed stage, which needs AWS credentials for the stage account:

```bash
cd integration-tests
./run-local.sh test
```

### Browser tests

`frontend/e2e/run-local.sh` runs the Playwright specs in `frontend/e2e/*.e2e.ts` against a Postgres container `mtg-e2e-pg` on port 55433 and a server container `mtg-e2e-server` on port 13735, so it can run beside `./test-local.sh`. Each spec names the game seed it plays in a line like `const GAME_SEED = 4;`. The script builds a release server, then starts it once per seed with `MTG_GAME_SEED` set and runs Playwright with `E2E_GAME_SEED`. The specs of other seeds skip themselves. Arguments go to Playwright.

```bash
cd frontend
npm run e2e:local
```

| Spec | Seed | What it plays |
|---|---|---|
| `seeded-game.e2e.ts` | 4 | Two browsers play three seeded turns, answer a decision and concede |
| `match-game-two.e2e.ts` | 4 | A best-of-three game 1, sideboarding, and game 2 |
| `removal-on-your-creature.e2e.ts` | 33 | Galvanic Discharge offers only your creature when the opponent has none |
| `bestow-target.e2e.ts` | 138 | Detective's Phoenix bestowed onto the creature the caster picks |
| `storm-turn.e2e.ts` | 356 | A Ruby Storm turn casts four spells, then Grapeshot with four copies |
| `blink-response.e2e.ts` | 2684 | Ephemerate flickers a creature in response to Lightning Bolt |

### Load test

`npm run load` in `integration-tests/` plays greedy-bot games against a running server and reports throughput, latency per operation, response sizes and errors. It exits 1 if the server answered any request with a 5xx. It reads `API_URL`, `INTEG_TEST_API_KEY`, `LOAD_GAMES` (50), `LOAD_MINUTES` (5), `LOAD_TURN_CAP` (20) and `LOAD_REPORT`. [integration-tests/src/load/README.md](integration-tests/src/load/README.md) has the settings, a run against a stage and measured numbers.

### Continuous integration

`.github/workflows/ci.yml` runs on pull requests and on pushes to `main`. One job runs `./gradlew assemble` and hands the generated code to the others. The other jobs:

- `rust`: `cargo fmt`, `cargo clippy` and `cargo test` on Rust 1.100.0. One clippy run and the `bot::` tests build the server with the `trained-bot` feature.
- `frontend`: `npm test`, `npm run lint` and `npm run build`.
- `infra`: lint, `npm test` and `cdk synth`.
- `docker`: builds the image.
- `integration`: the integration tests against a Postgres service container, with `MTG_GAME_SEED=1`.
- `e2e`: the browser tests with `MTG_GAME_SEED=4`, so it runs the specs that name seed 4.

The `integration` and `e2e` servers are built with the `trained-bot` feature and load `bots/bot/fixtures/parity/fixture-u00000001/policy.onnx`, an exported policy with random weights. The bot tests in `integration-tests/src/bot-opponent.integ.test.ts` and `frontend/e2e/vs-bot.e2e.ts` start a game against it. Against a server that offers no bot, the same files check that the option is off with its reason. Both jobs set `EXPECT_BOT_OPPONENT=1`, and the pipeline sets it for the integration tests after each deploy. The bot tests then fail when the server does not offer the bot. A server offers the bot only after the network chose a candidate of a probe decision, so a network that loads but cannot decide fails these tests too.

The soaks, the Postgres tests and the load test do not run in CI.

## Project structure

```
mtg-server/
├── model/                  # Smithy API model and Gradle codegen config
│   └── src/main/smithy/    # main, lobby, gameplay, match and cards models
├── server/                 # Rust server
│   └── src/
│       ├── main.rs         # Startup, routing, environment variables
│       ├── bin/mtg-admin.rs # Admin CLI: replay-check
│       ├── admin/          # The replay check
│       ├── seed.rs         # seed-cards binary (Scryfall import)
│       ├── handlers/       # One file per API area: lobby, gameplay, cards, matches
│       ├── conversions/    # Engine types to and from API types
│       ├── engine/         # Actions, legal actions, triggers, state-based actions
│       ├── game/           # Game state, cards, effects, layers, replacement effects, matches
│       ├── cards/          # Card definitions by deck, the registry and the frozen decklists
│       ├── deck/           # Decklist loading and format rules
│       ├── store.rs        # Postgres storage with an in-memory cache
│       ├── store/          # Writes, the action log, replay, matches, card data
│       ├── reconnect.rs    # Postgres client that reconnects
│       ├── telemetry/      # JSON logs and CloudWatch metrics
│       ├── soak/           # Bot players, soaks and the legal-sets check
│       └── player_tokens/  # Per-player secret tokens
├── frontend/               # React, react-three-fiber and Tauri client
├── integration-tests/      # Jest tests and the load test, on the generated TypeScript client
├── infra/                  # CDK app: service stacks and the CodePipeline
├── docs/runbook.md         # Restores, the stored game shape, alarms, the GitHub token
├── mtg-server-sdk/         # GENERATED Rust server SDK (do not edit)
├── smithy-rs/              # Git submodule: the smithy-rs code generator
├── .github/workflows/      # GitHub Actions CI
├── Dockerfile              # Container image for ECS Fargate
├── MagicComprehensiveRules.txt  # The Comprehensive Rules (effective Feb 27, 2026)
├── PROGRESS.md             # Dated log of the work on this branch
├── dev.sh                  # Postgres plus the server, for local development
└── test-local.sh           # Postgres, the server and the integration tests
```

## Why a git submodule?

The smithy-rs code generator (Kotlin) is not published to Maven Central, so it is built from source. `settings.gradle.kts` includes the `smithy-rs/` submodule with `includeBuild`, and `./gradlew assemble` builds it. The runtime crates the generated SDK depends on (`aws-smithy-*`) come from crates.io.

The submodule is about 200 MB. It is pinned to a release tag (`release-2026-03-16`). The tag in the `branch` field of `.gitmodules` is the one the CodePipeline clones.

To update smithy-rs:

```bash
cd smithy-rs
git fetch
git checkout release-YYYY-MM-DD
cd ..
git add smithy-rs
git config -f .gitmodules submodule.smithy-rs.branch release-YYYY-MM-DD
git add .gitmodules
git commit -m "Update smithy-rs to release-YYYY-MM-DD"
./gradlew assemble
```

## Infrastructure and deployment

`infra/` is a CDK (TypeScript) app with one service stack per stage and a self-mutating CodePipeline. [infra/README.md](infra/README.md) has the commands, the stacks and the alarms.

### AWS resources per stage

- VPC with NAT gateways (one on test and beta, two on gamma and prod).
- RDS PostgreSQL 16 (T4G.micro for test and beta, R6G.large for gamma and prod). Automated backups are kept 1 day on test, 7 days on beta and 14 days on gamma and prod. Deleting the stack takes a final snapshot, and gamma and prod have deletion protection on (`infra/lib/stage-durability.ts`).
- ECS Fargate behind an internal Application Load Balancer: one task on test and beta, two on gamma and prod.
- API Gateway REST API, reaching the ALB through a VPC Link and an NLB. `/ping` is open. Every other route needs an API key in the `x-api-key` header. The key selects the usage plan, which allows 500 requests a second with bursts of 1000. It does not authenticate a player. The player token in `x-mtg-player-token` is the only player authentication.
- S3 bucket for card images. On gamma and prod it is versioned and stays in the account when the stack is deleted.
- Secrets Manager secret for the database credentials.
- CloudWatch alarms, a dashboard and an SNS alarm topic. Set `alarmEmail` or `alarmHttpsEndpoint` in `infra/cdk.json` to give the topic a subscriber.

### Pipeline

The pipeline deploys `main` to two stages: **test**, then **beta**, and it ends there (`PIPELINE_STAGES` in `infra/lib/pipeline-stack.ts`). The app synthesizes no standalone stack unless `standalone` names one (`-c standalone=gamma` or `-c standalone=prod`), so `cdk deploy --all` cannot ship gamma or prod outside the pipeline. A standalone stack reuses the stage's fixed resource names, so do not synthesize one for test or beta in an account where the pipeline already deploys that stage.

On every push to `main`, the pipeline:

1. Pulls the source from GitHub.
2. Clones the pinned smithy-rs tag and runs `./gradlew assemble`.
3. Runs `npm ci`, `npm test` and `cdk synth` in `infra/`.
4. Builds the Docker image in CodeBuild.
5. Deploys each stage and runs the integration tests against it with the integration test API key.

The Dockerfile pulls base images from the ECR Public Gallery to avoid Docker Hub rate limits in CodeBuild.

### First-time setup

1. Store a GitHub personal access token in Secrets Manager:

   ```bash
   aws secretsmanager create-secret \
     --name mtg-server/github-token \
     --secret-string "ghp_your_token_here" \
     --region us-east-1
   ```

   - **Classic token**: select the `repo` and `admin:repo_hook` scopes.
   - **Fine-grained token**: select the `mtg-server` repository, then under Repository permissions set **Contents** to Read-only, **Webhooks** to Read and write, and **Metadata** to Read-only.

2. Bootstrap CDK if it is not bootstrapped yet:

   ```bash
   cd infra
   npx cdk bootstrap
   ```

3. Deploy the pipeline stack once:

   ```bash
   npm run cdk deploy MtgServerPipeline
   ```

### Manual deployment

```bash
cd infra
npm run cdk deploy -c standalone=test MtgServer-test
```

This builds the container image locally, so it needs Docker. The CDK app sets the image asset platform to `linux/amd64` (`ecr_assets.Platform.LINUX_AMD64`), so a build on an Apple Silicon Mac still produces an x86_64 image for Fargate. The Dockerfile itself has no `--platform` flag.

### Operations

[docs/runbook.md](docs/runbook.md) covers:

- restoring the database into a scratch stack, checking it with `mtg-admin replay-check`, and cutting a stage over to it;
- the two shapes of a stored game, the `STORE_CARDS_BY_NAME` rollout and the rollback limit it sets;
- what to do for each alarm, and adding alarm subscribers;
- rotating the GitHub token;
- what adding gamma and prod to the pipeline would take.

## Comprehensive Rules

`MagicComprehensiveRules.txt` holds the Comprehensive Rules (effective Feb 27, 2026). Code that implements a rule cites the rule number in a comment:

```rust
// CR 117.1
```

## License

TBD
