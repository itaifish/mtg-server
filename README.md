# Magic: The Gathering Game Server

A Rust server that implements the rules of Magic: The Gathering. The API is defined in Smithy and the server SDK is generated with [smithy-rs](https://github.com/smithy-lang/smithy-rs). A React frontend plays games through the same API.

Two frozen Modern decks, Boros Energy and Eldrazi Tron, play full games against each other. [PLANNING.md](PLANNING.md) has the design, the engine systems and the known gaps.

## Prerequisites

- **Rust** stable. CI pins 1.100.0. The Docker image builds with 1.94.
- **JDK 17+** for Smithy code generation. Check with `java -version`.
- **Node.js 20** for the frontend, the integration tests and the CDK app.
- **Docker** (or finch) for the local Postgres container.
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

The server needs Postgres. `./dev.sh` starts a Postgres 16 container (or reuses one) and runs the server on `http://localhost:13734`.

```bash
./dev.sh
```

The server reads its database from `DB_SECRET` (Secrets Manager JSON, used in AWS) or `DATABASE_URL` (a libpq connection string, used locally). `dev.sh` sets:

```
DATABASE_URL="host=localhost port=5432 user=mtg_admin password=localdev dbname=mtg"
```

### 4. Run the frontend

```bash
cd frontend
npm ci
npm run dev:local   # browser UI against the local server
```

[frontend/PLANNING.md](frontend/PLANNING.md) covers the other modes and the Tauri desktop app.

### Repeatable games

Set `MTG_GAME_SEED` to an unsigned 64-bit integer to pin the random seed of every game the server creates:

```bash
MTG_GAME_SEED=42 ./dev.sh
```

The server reads the variable once at startup and refuses to start when the value is not a number. With the same seed and the same decklists, two games shuffle the same way and pick the same player to choose who goes first. Leave it unset everywhere else: with a pinned seed every player can work out the order of every library.

## Tests

| Suite | Command | Notes |
|---|---|---|
| Server unit tests | `cargo test -p mtg-server` | More than 1000 tests. Includes stacked and greedy Boros vs Tron games. |
| Lint and format | `cargo clippy -p mtg-server --all-targets --no-deps -- -D warnings` and `cargo fmt -p mtg-server --check` | The generated SDK is excluded from both. |
| Integration tests | `./test-local.sh` | Starts Postgres and the server, then runs `npm test` in `integration-tests/`. |
| Integration tests against a stage | `cd integration-tests && ./run-local.sh test` | Needs AWS credentials for the stage account. |
| Frontend | `cd frontend && npm test && npm run lint && npm run build` | Vitest, ESLint, then `tsc` and the Vite build. |
| Infra | `cd infra && npm test` | Jest with CDK snapshot tests. |

`./test-local.sh` passes `MTG_GAME_SEED` to the server, so `MTG_GAME_SEED=42 ./test-local.sh` replays an integration run with the same shuffles. It uses finch when finch can list containers and docker otherwise. All integration runs share one container named `mtg-postgres` on port 5432, so run them one at a time.

The integration suite `boros-tron.integ.test.ts` plays a whole Boros vs Tron game over HTTP with a greedy player on both sides. There is no separate soak runner yet. To soak locally, repeat that suite with different seeds:

```bash
for seed in 1 2 3 4 5; do MTG_GAME_SEED=$seed ./test-local.sh || break; done
```

### Continuous integration

`.github/workflows/ci.yml` runs on pull requests and on pushes to `main`. One job runs `./gradlew assemble` and hands the generated code to the others. A Docker job builds the image. The other jobs run the Rust checks, the frontend checks, the infra tests and `cdk synth`, and the integration tests against a Postgres service container with `MTG_GAME_SEED=1`.

## Project structure

```
mtg-server/
├── model/                  # Smithy API model and Gradle codegen config
│   └── src/main/smithy/    # main.smithy (service), lobby.smithy, gameplay.smithy
├── server/                 # Rust server (rules engine, handlers, storage)
│   └── src/
│       ├── main.rs         # Startup, routing, MTG_GAME_SEED
│       ├── seed.rs         # seed-cards binary (Scryfall import)
│       ├── handlers/       # One file per API area: lobby, gameplay, cards
│       ├── conversions/    # Engine types to and from API types
│       ├── engine/         # Actions, legal actions, triggers, state-based actions
│       ├── game/           # Game state, cards, effects, layers, replacement effects
│       ├── cards/          # Card definitions and the registry
│       ├── deck/           # Decklist and sideboard loading
│       ├── store.rs        # Postgres storage with an in-memory cache
│       └── player_tokens/  # Per-player secret tokens
├── frontend/               # React, react-three-fiber and Tauri client
├── integration-tests/      # Jest tests that use the generated TypeScript client
├── infra/                  # CDK app: service stacks and the CodePipeline
├── mtg-server-sdk/         # GENERATED Rust server SDK (do not edit)
├── smithy-rs/              # Git submodule: the smithy-rs code generator
├── .github/workflows/      # GitHub Actions CI
├── Dockerfile              # Container image for ECS Fargate
├── MagicComprehensiveRules.txt  # The Comprehensive Rules (effective Feb 27, 2026)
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

`infra/` is a CDK (TypeScript) app with one service stack per stage and a self-mutating CodePipeline.

### AWS resources per stage

- VPC with NAT gateways
- RDS PostgreSQL 16 (T4G.micro for test and beta, R6G.large for gamma and prod). Automated backups are kept 1 day on test, 7 days on beta and 14 days on gamma and prod. Deleting the stack takes a final snapshot, and gamma and prod have deletion protection on.
- ECS Fargate behind an internal Application Load Balancer
- API Gateway REST API, reaching the ALB through a VPC Link and an NLB. `/ping` is open. Every other route needs an API key in the `x-api-key` header. The key selects the usage plan that throttles the caller; it does not authenticate a player. The player token in `x-mtg-player-token` is the only player authentication.
- S3 bucket for card images. On gamma and prod it is versioned and stays in the account when the stack is deleted.
- Secrets Manager secret for the database credentials
- CloudWatch alarms and an SNS alarm topic. Set `alarmEmail` or `alarmHttpsEndpoint` in `infra/cdk.json` to give the topic a subscriber.

### Pipeline

The pipeline deploys `main` to two stages: **test**, then **beta**, and it ends there. The app synthesizes no standalone stack unless `standalone` names one (`-c standalone=gamma` or `-c standalone=prod`), so `cdk deploy --all` cannot ship gamma or prod outside the pipeline. A standalone stack reuses the stage's fixed resource names, so do not synthesize one for test or beta in an account where the pipeline already deploys that stage.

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

[docs/runbook.md](docs/runbook.md) covers restoring the database into a scratch stack and cutting a stage over to it, what to do for each alarm, adding alarm subscribers, rotating the GitHub token, and what adding gamma and prod to the pipeline would take.

## Comprehensive Rules

`MagicComprehensiveRules.txt` holds the Comprehensive Rules (effective Feb 27, 2026). Code that implements a rule cites the rule number in a comment:

```rust
// CR 117.1
```

## License

TBD
