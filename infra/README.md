# MTG Server CDK app

This app defines one service stack per stage and a self-mutating CodePipeline. The pipeline deploys `main` to **test**, then **beta**, and ends there. It does not deploy gamma or prod.

## Commands

Run these from `infra/` with Node 20. The app synthesizes with `ts-node`; no separate compile step is needed.

```bash
npm ci
npm test                 # Jest snapshot tests
npm run lint             # ESLint and Prettier
CDK_DEFAULT_ACCOUNT=<account> CDK_DEFAULT_REGION=us-east-1 npx cdk synth --quiet
```

`npx cdk synth` writes the templates to `cdk.out/`. The CDK context in `cdk.context.json` holds the availability zones of the deploy account.

## Stacks

The app always synthesizes `MtgServerPipeline`. It synthesizes a standalone service stack only when `standalone` names one stage:

```bash
cd infra
npx cdk deploy -c standalone=test MtgServer-test
npx cdk deploy -c standalone=gamma MtgServer-gamma
```

Standalone stacks exist for manual deploys. Each reuses the fixed resource names of its stage, so two standalone stacks for one stage, or a standalone stack beside the pipeline's copy of that stage, collide. Gamma and prod are outside the pipeline and are deployed only this way.

A standalone synth builds the container image for `linux/amd64` (`ecr_assets.Platform.LINUX_AMD64`) even on an Apple Silicon Mac, because Fargate runs x86_64 tasks.

## Alarm subscriptions

Every stage has an SNS alarm topic and CloudWatch alarms. The topic has no subscriber until one is set, and then every alarm in that stage is delivered. The email address gets a confirmation message first; the subscription does nothing until someone confirms it. The HTTPS endpoint has to confirm the SNS `SubscriptionConfirmation` message.

Set the subscribers in `cdk.json` so every synth uses them:

```json
{
  "context": {
    "alarmEmail": "ops@example.com",
    "alarmHttpsEndpoint": "https://example.com/sns/mtg-alarms"
  }
}
```

Or pass them for one deploy:

```bash
npx cdk deploy -c standalone=prod -c alarmEmail=ops@example.com MtgServer-prod
```

Both values are optional and independent. `alarmHttpsEndpoint` must start with `https://`. The app reads the values from context and passes them to each pipeline stage as stack props.

The topic policy lets CloudWatch publish only for alarms named `mtg-server-<stage>-*` in the stack account and Region.

## Alarms

`addAlarms` in `lib/infra-stack.ts` creates these alarms for each stage, named `mtg-server-<stage>-<Name>`, plus the dashboard `mtg-server-<stage>`. Each period is 1 minute. "Sustained" means 3 of 5 periods, and "immediate" means 1 of 1.

| Alarm | Fires when | Evaluation |
|---|---|---|
| `FaultRate` | More than 5% of requests return a 5xx | Sustained |
| `P99Latency` | p99 latency is above 1000 ms | Sustained |
| `UnimplementedHits` | A request reaches a rules path the engine does not implement | Immediate |
| `DatabaseErrors` | A Postgres query or connection fails | Immediate |
| `RunningTasks` | Fewer tasks run than the stage wants (1 on test and beta, 2 on gamma and prod), or Container Insights sends nothing | Sustained |
| `AlbUnhealthyHosts` | The ALB reports an unhealthy task | Sustained |
| `NlbUnhealthyHosts` | The NLB reports the ALB as unhealthy | Sustained |

The server publishes the request and engine metrics as CloudWatch embedded metrics in the `MtgServer` namespace with a `Stage` dimension (`EMF_NAMESPACE`, `EMF_METRICS`). [docs/runbook.md](../docs/runbook.md#alarm-responses) has the response to each alarm.

## Container environment

The task gets `RUST_LOG=info`, `STAGE=<stage>` and the `DB_SECRET` secret. No stage sets `STORE_CARDS_BY_NAME`, so every stage writes games with the full card definitions. The runbook section "Stored game shape and the rollback limit" says when to add it.

## Restoring into a scratch stack

The `scratch` stage exists only to check a restored database. It needs a snapshot and no other stage accepts one:

```bash
npx cdk deploy -c standalone=scratch -c restoreSnapshot=<snapshot id or ARN> MtgServer-scratch
```

[docs/runbook.md](../docs/runbook.md) has the whole restore, the per-stage backup settings from `lib/stage-durability.ts`, and the GitHub token rotation that uses `-c githubTokenVersionId=<VersionId>`.

## API keys

The stack creates two API keys and prints their ids as outputs. Retrieve a key value with:

```bash
aws apigateway get-api-key --api-key <id> --include-value --query value --output text
```

The API key selects the usage plan, which allows 500 requests a second with bursts of 1000, shared by both keys. It does not authenticate a player. Player authentication is the `x-mtg-player-token` header that `CreateGame` and `JoinGame` return.

## First-time pipeline setup

1. Store a GitHub token with read access to this repository in Secrets Manager as `mtg-server/github-token`.
2. Bootstrap CDK in the account and Region: `npx cdk bootstrap`.
3. Deploy the pipeline stack: `npx cdk deploy MtgServerPipeline`.

The pipeline's integration-test steps read the integration API key id from the stage output and fetch the key value from API Gateway in the deploy Region.
