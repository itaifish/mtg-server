# Load test over HTTP

`npm run load` plays bot games against a running server for a fixed time and
reports throughput, latency per operation, response sizes, and errors. Each
of `LOAD_GAMES` slots plays one game at a time with the greedy driver in
`greedy-player.ts`, and starts the next game when one ends. The slots cycle
through every ordered pair of Boros Energy, Eldrazi Tron, and Pinnacle
Affinity. When the time is up, each slot stops its game where it is and
concedes it.

The run exits with status 1 if the server answered any request with a 5xx.
The SDK retries some failed requests, and the count includes every attempt.

## Settings

| Variable              | Default  | Meaning                                         |
| --------------------- | -------- | ----------------------------------------------- |
| `API_URL`             | required | The server, such as `http://localhost:13734`    |
| `INTEG_TEST_API_KEY`  | none     | Sent as `x-api-key`; needed for a deployed stage |
| `LOAD_GAMES`          | 50       | Games in play at the same time                  |
| `LOAD_MINUTES`        | 5        | How long to run                                 |
| `LOAD_TURN_CAP`       | 20       | A game stops after this many turns              |
| `LOAD_REPORT`         | none     | A path to write the summary to as JSON          |

## Local server

Start Postgres and a release build of the server the way `test-local.sh`
does, then:

```sh
cd integration-tests
API_URL=http://localhost:13734 npm run load
```

A debug build answers several times slower, so measure with
`cargo build --release`.

## A deployed stage

The stage sits behind API Gateway, which needs the integration test API
key. The stack outputs name the URL and the key id. For the `test` stage:

```sh
export AWS_DEFAULT_REGION=us-east-1
STACK=Deploy-test-MtgServer-test
API_URL=$(aws cloudformation describe-stacks --stack-name "$STACK" \
  --query "Stacks[0].Outputs[?OutputKey=='ApiUrl'].OutputValue" --output text)
KEY_ID=$(aws cloudformation describe-stacks --stack-name "$STACK" \
  --query "Stacks[0].Outputs[?OutputKey=='IntegTestApiKeyId'].OutputValue" --output text)
INTEG_TEST_API_KEY=$(aws apigateway get-api-key --api-key "$KEY_ID" \
  --include-value --query value --output text)
API_URL="$API_URL" INTEG_TEST_API_KEY="$INTEG_TEST_API_KEY" \
  LOAD_GAMES=200 LOAD_MINUTES=30 npm run load
```

The roadmap target is 200 games on `test` for 30 minutes with no 5xx. The
usage plan in `infra/lib/infra-stack.ts` allows 500 requests a second with
bursts of 1000, shared by the frontend key and the integration test key. A
local run of 10 games already sent about 1100 requests a second, so expect
API Gateway to answer some requests with 429. A 429 is the plan's limit and
not the server's, and it does not fail the run. Every game the run creates
stays in the stage's database as a finished game.

## Measured on a Cloud Desktop

50 games for 5 minutes against a local release build and Postgres 16 in
Docker, on a 32-core host, on 2026-12-16. "Embedded" is the build that
stored every card definition in each row. "By name" is the build that
stores registry cards by name.

| Measure                          | Embedded | By name |
| -------------------------------- | -------- | ------- |
| Requests a second                | 309      | 1111    |
| Games played to the end          | 41       | 181     |
| GetGameState p50 / p99 ms        | 199 / 386 | 59 / 90 |
| GetLegalActions p50 / p99 ms     | 198 / 387 | 59 / 90 |
| SubmitAction p50 / p99 ms        | 403 / 675 | 110 / 150 |
| Mean `state` column, JSON bytes  | 173,159  | 28,210  |
| Mean `starting_state`, JSON bytes | 323,246 | 28,675  |
| Mean `state` on disk, bytes      | 28,755   | 6,789   |
| 5xx responses                    | 0        | 0       |

The GetGameState response was about 8,200 to 8,800 bytes in both builds,
since it never carried card definitions.

## Reading the report

- `per s` is requests per second for the operation over the whole run.
- `p50`, `p95`, and `p99` are nearest-rank percentiles of the time the client
  waited, retries included.
- `bytes` is the mean `Content-Length` of the responses.
- `SubmitAction 400 IllegalActionError` entries are mostly passes refused
  while a decision is open. The driver answers the decision and the game
  goes on, so these do not abort a game.
- An entry under `Game` is a game the driver gave up on, with the reason.
