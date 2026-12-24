# MTG Server runbook

Every command runs in `us-east-1` with credentials for the stage account. The pipeline names a stage stack `Deploy-<stage>-MtgServer-<stage>` (`Deploy-beta-MtgServer-beta`). A standalone stack is named `MtgServer-<stage>`.

None of the procedures below has been run against a deployed stage yet. Treat the first run as a rehearsal on `test` or `beta`.

## Backups and what survives a delete

`infra/lib/stage-durability.ts` holds one row per stage.

| Stage | RDS backup retention | RDS deletion protection | RDS on stack delete | Card image bucket |
|---|---|---|---|---|
| test | 1 day | off | final snapshot | deleted with the stack |
| beta | 7 days | off | final snapshot | deleted with the stack |
| gamma, prod | 14 days | on | final snapshot, automated backups kept | versioned, retained |
| scratch | 1 day | off | deleted (it is a copy) | deleted with the stack |

The retention period is also how far back a point-in-time restore reaches. On gamma and prod a stack delete fails until someone turns deletion protection off by hand, and the card image bucket stays in the account after the stack is gone.

## Restore the database

The restore goes through three steps: restore to a point in time, check the copy in a scratch stack, then cut the stage over to it. Writes made after the restore time are lost.

### 1. Restore to a point in time

```bash
STAGE=beta
STACK=Deploy-$STAGE-MtgServer-$STAGE
SOURCE_DB=$(aws cloudformation describe-stack-resources --stack-name "$STACK" \
  --query "StackResources[?ResourceType=='AWS::RDS::DBInstance'].PhysicalResourceId" --output text)

# The earliest and latest times the backups can restore to
aws rds describe-db-instance-automated-backups --db-instance-identifier "$SOURCE_DB" \
  --query 'DBInstanceAutomatedBackups[0].RestoreWindow'

read -r SUBNET_GROUP INSTANCE_CLASS < <(aws rds describe-db-instances --db-instance-identifier "$SOURCE_DB" \
  --query 'DBInstances[0].[DBSubnetGroup.DBSubnetGroupName,DBInstanceClass]' --output text)
DB_SECURITY_GROUP=$(aws rds describe-db-instances --db-instance-identifier "$SOURCE_DB" \
  --query 'DBInstances[0].VpcSecurityGroups[0].VpcSecurityGroupId' --output text)
RESTORE_ID=mtg-$STAGE-restore-$(date -u +%Y%m%d%H%M)

aws rds restore-db-instance-to-point-in-time \
  --source-db-instance-identifier "$SOURCE_DB" \
  --target-db-instance-identifier "$RESTORE_ID" \
  --restore-time 2026-12-15T18:00:00Z \
  --db-subnet-group-name "$SUBNET_GROUP" \
  --vpc-security-group-ids "$DB_SECURITY_GROUP" \
  --db-instance-class "$INSTANCE_CLASS" \
  --no-multi-az --no-publicly-accessible
aws rds wait db-instance-available --db-instance-identifier "$RESTORE_ID"
```

Use `--use-latest-restorable-time` in place of `--restore-time` to restore to the last moment the backups cover. The restored instance sits in the stage's subnets with the stage's database security group, so the stage's tasks can reach it in step 3.

### 2. Check the copy in a scratch stack

Snapshot the restored instance and deploy the `scratch` stage from that snapshot. The scratch stack has a VPC, database, service and API separate from every other stage, and its database gets a new password in a secret that CDK names.

```bash
aws rds create-db-snapshot --db-instance-identifier "$RESTORE_ID" --db-snapshot-identifier "$RESTORE_ID"
aws rds wait db-snapshot-available --db-snapshot-identifier "$RESTORE_ID"

cd infra
CDK_DEFAULT_ACCOUNT=<account> CDK_DEFAULT_REGION=us-east-1 \
  npx cdk deploy -c standalone=scratch -c restoreSnapshot="$RESTORE_ID" MtgServer-scratch
```

The app refuses `restoreSnapshot` on every stage but `scratch`, and refuses `scratch` without it. Only one scratch stack can exist in an account at a time, because its resource names are fixed.

Then run the action-log replay check against the scratch database. `mtg-admin replay-check` reads every game that has a `starting_state` and that the build running it both started and saved last, replays its action log through the engine, and compares the result with the stored `state`. It opens a read-only session, so it cannot change the copy. The image carries `mtg-admin` next to the server. Run it as a one-off task from the scratch service's task definition, which gives it the scratch database secret and the service's security group:

```bash
SCRATCH=MtgServer-scratch
SCRATCH_CLUSTER=$(aws cloudformation describe-stack-resources --stack-name "$SCRATCH" \
  --query "StackResources[?ResourceType=='AWS::ECS::Cluster'].PhysicalResourceId" --output text)
SCRATCH_SERVICE=$(aws cloudformation describe-stack-resources --stack-name "$SCRATCH" \
  --query "StackResources[?ResourceType=='AWS::ECS::Service'].PhysicalResourceId" --output text)
SCRATCH_LOG_GROUP=$(aws cloudformation describe-stack-resources --stack-name "$SCRATCH" \
  --query "StackResources[?ResourceType=='AWS::Logs::LogGroup'].PhysicalResourceId" --output text)
TASK_DEFINITION=$(aws ecs describe-services --cluster "$SCRATCH_CLUSTER" --services "$SCRATCH_SERVICE" \
  --query 'services[0].taskDefinition' --output text)
NETWORK=$(aws ecs describe-services --cluster "$SCRATCH_CLUSTER" --services "$SCRATCH_SERVICE" \
  --query 'services[0].networkConfiguration' --output json)

TASK=$(aws ecs run-task --cluster "$SCRATCH_CLUSTER" --task-definition "$TASK_DEFINITION" \
  --launch-type FARGATE --network-configuration "$NETWORK" \
  --overrides '{"containerOverrides":[{"name":"web","command":["mtg-admin","replay-check","--all"]}]}' \
  --query 'tasks[0].taskArn' --output text)
aws ecs wait tasks-stopped --cluster "$SCRATCH_CLUSTER" --tasks "$TASK"
aws ecs describe-tasks --cluster "$SCRATCH_CLUSTER" --tasks "$TASK" \
  --query 'tasks[0].containers[0].exitCode' --output text
aws logs tail "$SCRATCH_LOG_GROUP" --since 1h --log-stream-names "MtgService/web/${TASK##*/}"
```

`aws ecs wait tasks-stopped` gives up after 10 minutes. Run it again if the task is still running. The exit code decides the step:

| Exit code | Meaning | Next |
|---|---|---|
| 0 | Every game the check compared replays to its stored state. The log ends with `games checked: N, matching: N, mismatches: 0`, and then `skipped (started or saved by another build): M` when the copy holds games that another build started or saved last. | Go on. `N` is 0 only in a run with `--since` or `--game-id`, and such a run shows nothing about the copy: read the notes on `started_by` and `saved_by` below. |
| 1 | At least one game does not. Each `MISMATCH <game id>: ...` line names the game and the first field that differs, an action the engine refused, or a log with missing actions. | Do not cut over to this copy. |
| 2 | The check did not run to the end, or `--all` without `--since` found no started game, or it skipped every started game and compared none. The `error:` line says why, such as a database it could not reach. When the error came after the first game, the lines above it hold the games checked so far and `listed games not reached before the error: K`. | Fix the cause and run the task again. A copy with no started game lost its games, unless the stage had none. For `another build started or last saved every started game`, read the notes below: the copy is not proven intact and not proven damaged. |

Every save writes the id of the build that made it to the `saved_by` column of the game row. The save that starts a game also writes that id to `started_by`, and no later save changes it. The check compares a row only when `started_by` and `saved_by` both hold the id of the build that runs the check. It counts every other started game in `skipped (started or saved by another build): M`. A skipped game is not a mismatch. A run with `--all` and no `--since` that skipped every started game exits 2, because it compared nothing.

Each column guards against a difference that an intact copy shows:

- `saved_by`: a row never changes after its last save. When a build adds a field to the game state, the rows that earlier builds saved lack it. The replay fills the field, the stored state loads it with its default value, and the two differ. `turn_trackers.cards_drawn_this_turn` is such a field.
- `started_by`: the replay runs the whole log through the engine of the build that runs the check. When a build changes a rule, an action that the earlier engine played can end differently or be refused. A game that started under the earlier build and was saved by the newer one then reads as a mismatch, and `--since` does not leave it out, because the row was saved after the deploy.

- Deploy the scratch stack from the commit the stage runs. The check then compares every game that started since that build went out. A build with another id skips them all. Right after a deploy, the games that started before it are skipped, and the check exits 2 until a game has started and been saved under the new build.
- The build id is the content of `GIT_SHA` when the build was compiled with that variable set. The image build does not set it, so the id is `src-` and a hash of `server/src`, `server/build.rs`, `server/Cargo.toml` and `Cargo.lock`. Two images built from the same files have the same id, and a commit that changes none of those files keeps it. `mtg-admin --help` prints the id of the build.
- `games checked: 0` with a skipped count shows that the rows are in the copy and nothing more. To see which builds started and saved them: `SELECT started_by, saved_by, COUNT(*) FROM games WHERE starting_state IS NOT NULL GROUP BY started_by, saved_by`. A row with no `saved_by` was last saved by a build from before that column, and a row with no `started_by` started before that column.
- Pass `--since` when `saved_by` can name the wrong build. A build from before the column saves a row without changing `saved_by`. So after the rolling deploy that first brings the column, and after a rollback to a build from before it, a row can name the newer build while an older task saved it last. Such a row can read as a mismatch. `"--all","--since","<UTC time the deploy of the running build finished>"` leaves those rows out, because every task that saved a row after that time ran the running build.

To look at one game again, replace `"--all"` with `"--game-id","<game id>"`. On a large database, `"--all","--since","2026-12-01"` checks only the games saved at or after that UTC date, and `"--limit","500"` checks only the 500 newest that the build saved. With `--since`, a run that finds no started game exits 0, and so does a run that skipped every game it found. `mtg-admin --help` lists every option.

Against a database that a shell can reach, such as the local one, the same check is `cargo run --bin mtg-admin -- replay-check --all --database-url "host=localhost port=5432 user=mtg_admin password=localdev dbname=mtg"`.

The options of `mtg-admin replay-check` (`server/src/admin/mod.rs`):

| Option | Effect |
|---|---|
| `--game-id ID` | Check one game. |
| `--all` | Check every started game, newest first. Pass exactly one of `--game-id` and `--all`. |
| `--since DATE` | With `--all`: only games saved at or after DATE in UTC, such as `2026-12-15` or `2026-12-15T18:00:00Z`. |
| `--limit N` | With `--all`: check at most N games. |
| `--database-url URL` | A Postgres connection string. Without it, the check reads `DB_SECRET` or `DATABASE_URL`, as the server does. |
| `--tls` | Use TLS with `--database-url`. |
| `--statement-timeout-secs N` | Cancel a statement after N seconds. The default is 30. |

Then check the API on the copy:

- `curl -s "$SCRATCH_API_URL/ping"` returns 200.
- With the scratch API key (`aws apigateway get-api-key --api-key <ApiKeyId output> --include-value --query value --output text`), `GET /games?status=FINISHED&limit=50` and `GET /games?status=IN_PROGRESS&limit=50` list the games the source stage listed at the restore time.
- `GET /games/<gameId>` answers for a few of those games.
- The integration tests pass against the scratch API: `cd integration-tests && API_URL=<scratch ApiUrl> INTEG_TEST_API_KEY=<scratch integ key> npm test`. They only create new games, so they prove the schema and the service work, not that old games are intact.

Once the copy passes, delete the scratch stack:

```bash
npx cdk destroy -c standalone=scratch -c restoreSnapshot="$RESTORE_ID" MtgServer-scratch
```

### 3. Cut over

The cutover swaps the identifiers of the two instances. The endpoint hostname comes from the identifier, so the stage's secret, which holds that hostname and the admin password the restored instance inherited, keeps working.

```bash
CLUSTER=$(aws cloudformation describe-stack-resources --stack-name "$STACK" \
  --query "StackResources[?ResourceType=='AWS::ECS::Cluster'].PhysicalResourceId" --output text)
SERVICE=$(aws cloudformation describe-stack-resources --stack-name "$STACK" \
  --query "StackResources[?ResourceType=='AWS::ECS::Service'].PhysicalResourceId" --output text)

# Stop the writes
aws ecs update-service --cluster "$CLUSTER" --service "$SERVICE" --desired-count 0
aws ecs wait services-stable --cluster "$CLUSTER" --services "$SERVICE"

aws rds modify-db-instance --db-instance-identifier "$SOURCE_DB" \
  --new-db-instance-identifier "$SOURCE_DB-old" --apply-immediately
aws rds wait db-instance-available --db-instance-identifier "$SOURCE_DB-old"
aws rds modify-db-instance --db-instance-identifier "$RESTORE_ID" \
  --new-db-instance-identifier "$SOURCE_DB" --apply-immediately
aws rds wait db-instance-available --db-instance-identifier "$SOURCE_DB"
```

The `wait` can return before the rename finishes. Check that `aws rds describe-db-instances --db-instance-identifier "$SOURCE_DB" --query 'DBInstances[0].Endpoint.Address'` names the original hostname before going on.

Give the restored instance the stage's settings. For gamma and prod:

```bash
aws rds modify-db-instance --db-instance-identifier "$SOURCE_DB" --apply-immediately \
  --multi-az --backup-retention-period 14 --deletion-protection
```

For beta, `--backup-retention-period 7`. For test, `1`. Then start the service again with the stage's task count (1 for test and beta, 2 for gamma and prod), and check it:

```bash
aws ecs update-service --cluster "$CLUSTER" --service "$SERVICE" --desired-count 1
aws ecs wait services-stable --cluster "$CLUSTER" --services "$SERVICE"
curl -s "$STAGE_API_URL/ping"
```

CloudFormation now tracks the restored instance under the original identifier. Run drift detection on the stage stack (`aws cloudformation detect-stack-drift --stack-name "$STACK"`); the next pipeline deploy sets any property that drifted back to the template.

Keep `$SOURCE_DB-old` until the stage has run cleanly for a day. Deleting it needs deletion protection off on gamma and prod, and that is a decision for a person, not a script. Delete the `$RESTORE_ID` snapshot at the same time.

## Stored game shape and the rollback limit

A game row holds each card in one of two shapes. The server reads both. `STORE_CARDS_BY_NAME` chooses the one it writes, and the server reads the variable once at startup.

| Shape | Written when | A card in the row | Builds that can read it |
|---|---|---|---|
| Embedded | `STORE_CARDS_BY_NAME` is unset or `false` (the default) | The full definition and every field | Every build |
| By name | `STORE_CARDS_BY_NAME=true` | The card name for a registry card, and only the fields that differ from their starting value | Builds from commit `19304c0` (`Store registry cards by name`) on |

A build from before `19304c0` fails to load a row stored by name, and every request for that game answers 500. Two things put such a build next to such a row: a rolling deploy, where old and new tasks serve together (`minHealthyPercent` is 100, and gamma and prod run two tasks), and a rollback. So the shape goes out in two deploys.

1. Deploy the build that reads both shapes, with `STORE_CARDS_BY_NAME` unset. Every task still writes the embedded shape, so the tasks of the build before it can read every row, and a rollback to any earlier build is safe.
2. In a later deploy, add `STORE_CARDS_BY_NAME: 'true'` to the container `environment` in `infra/lib/infra-stack.ts`. Do this only when the build that runs on every task of the stage, which is the build a rollback goes back to, already reads both shapes.

Check the shape a task writes in its startup log line:

```bash
aws logs tail "$LOG_GROUP" --since 10m --filter-pattern '"shape of the cards in a stored game"'
```

The line holds `"write_shape":"Embedded"` or `"write_shape":"ByName"`. A value other than `true` or `false` stops the task at startup with `STORE_CARDS_BY_NAME: "<value>" is neither true nor false`, which shows as `RunningTasks` and as a deploy that the circuit breaker rolls back.

After step 2:

- Roll back only to a build that reads both shapes. A rollback to the build of step 1 is safe: it reads the rows stored by name and writes the embedded shape again.
- Never roll back to a build from before `19304c0`. Every game saved since step 2 would fail to load, and a finished game is never saved again, so the rows do not heal.
- To stop writing names without a rollback, remove the variable (or set it to `false`) and deploy. Rows stored by name stay readable.
- A deploy that adds a card, or gives a card a new name, cannot be rolled back for the games that hold the new name. A task of the build before does not know the name, so it answers 500 for such a game with `no card in the registry is named "<name>"` in the log: during the rolling deploy while old tasks still serve, and after a rollback until the newer build is deployed again. An embedded row has this limit only when the definition of the card holds a value, such as a new effect, that the older build cannot read.
- With `STORE_CARDS_BY_NAME=true`, ship a new name in two deploys, and never in one. The first deploys a build that reads the name and does not write it. The second deploys the build that writes it, once the first runs on every task.
  - A rename from `A` to `B`: in the first deploy, add `RetiredName { name: "B", retirement: Retirement::RenamedTo("A") }` to `RETIRED`. In the second, rename the card and turn the entry around: `name: "A"`, `RenamedTo("B")`.
  - A new card `C`: in the first deploy, write the card and list it in `RETIRED` as `Retirement::Removed`, not in a card set, so no deck can hold it. In the second, move it to a card set and delete the entry.
- With the switch unset, which is the default on every stage, a deploy that adds cards can go out in one step when no new card holds a value that the build before cannot read. A card that brings a new effect, keyword or permission is the exception: an embedded row carries the full definition, so a task of the build before answers 500 for each game that holds the card, during the rolling deploy and after a rollback. The Izzet Prowess deck went out that way in one deploy (`Tempo` effects, `MayCastPlotted`, `AttacksEachCombat`). The two-deploy order above avoids it: the first deploy teaches the engine the new values and keeps the cards out of every card set.
- A task of a build from before `Add a lobby option to play against the trained bot` breaks bot games in two ways. It drops the bot marker when it saves a bot game, so no task plays the bot's seat in that game again. The game stalls until the bot's clock runs out, or until the person concedes when the game has no time bank. It also ignores `botOpponent` in a create request, so the person gets a lobby that waits for a second player. Both happen in two windows:
  - The first deploy of that commit, while old and new tasks both serve. Each request that an old task answers is at risk, and the window closes when the last old task stops.
  - A rollback past that commit. Every open bot game stalls at its next save.

A stage that ran a build between `19304c0` and the build that added the switch wrote rows by name with no switch. Treat that stage as past step 2.

Rows stored by name tie stored games to the card registry in `engine/src/cards/`:

- A card that is renamed or removed needs an entry in `RETIRED` in `engine/src/cards/registry.rs` in the same change. Without it, every stored game that holds the old name fails to load.
- A change to a card's definition changes that card in every game stored by name, and in the replay of every logged game that holds it.
- A row stored by name carries `card_registry`, a fingerprint of the registry that wrote it. `mtg-admin replay-check` logs `the log was saved with another card registry` for a game whose log was written by a build with a different registry. A replay mismatch on such a game may come from a card that changed, not from an engine bug.

## Alarm responses

Each stage has these alarms, named `mtg-server-<stage>-<Name>`, and the dashboard `mtg-server-<stage>`. The service logs are in the stack's `AWS::Logs::LogGroup`:

```bash
LOG_GROUP=$(aws cloudformation describe-stack-resources --stack-name "$STACK" \
  --query "StackResources[?ResourceType=='AWS::Logs::LogGroup'].PhysicalResourceId" --output text)
aws logs tail "$LOG_GROUP" --since 30m --filter-pattern ERROR
```

| Alarm | Fires when | First checks | Response |
|---|---|---|---|
| `FaultRate` | More than 5% of requests return a 5xx in 3 of 5 minutes | The `5xx rate` and `Database errors` graphs; `ERROR` lines in the log group; the pipeline's last deploy time | A deploy within the hour is the first suspect: roll back by releasing the previous commit through the pipeline. "Stored game shape and the rollback limit" says which builds a stage can go back to. A database cause goes to `DatabaseErrors`. |
| `P99Latency` | p99 latency is above 1000 ms in 3 of 5 minutes | `Active games` and `Version conflict retries` graphs; RDS `CPUUtilization` and `DatabaseConnections` | Retries climbing means two writers fight over one game; find the game id in the logs. A busy database with many active games needs more tasks or a larger instance, which is a stack change. |
| `UnimplementedHits` | Any request reaches a rules path the engine does not implement | The log line names the card or rule | Not an outage. File a bug with the game id and the log line. The player sees an error for that action only. |
| `DatabaseErrors` | Any Postgres query or connection fails | `aws rds describe-events --source-identifier "$SOURCE_DB" --source-type db-instance --duration 60`; the instance status; `FreeStorageSpace` | A failover or a maintenance reboot clears without action within minutes. Full storage needs `maxAllocatedStorage` raised in `infra-stack.ts`. Lost data goes to the restore above. |
| `RunningTasks` | Fewer tasks run than the stage wants, in 3 of 5 minutes, or Container Insights sends nothing | `aws ecs describe-services --cluster "$CLUSTER" --services "$SERVICE" --query 'services[0].events[:5]'`; the `stoppedReason` of recent tasks from `aws ecs describe-tasks` | An image pull or secret error points at the last deploy. A task that exits on start logs why in the log group; a bad `DB_SECRET` or an unreachable database shows there. |
| `AlbUnhealthyHosts` | The ALB marks a task unhealthy in 3 of 5 minutes | Whether `/ping` answers in the task logs; `RunningTasks` | ECS replaces tasks that fail the health check. If it keeps happening, the task starts but cannot serve `/ping`, which usually means the database is unreachable. |
| `NlbUnhealthyHosts` | The NLB marks the ALB unhealthy in 3 of 5 minutes | The ALB listener and its security group; whether `AlbUnhealthyHosts` fires too | With healthy tasks behind the ALB, the path from the NLB to the ALB is broken: check the NLB security group rule for the VPC CIDR on port 80. |

During a database failover, a write that lost its reply and then failed to reconnect answers 500 without checking whether it landed, and a write that reconnected but found the row changed by another task answers 503 (`WriteUnconfirmedError`, log line `a write lost its reply and the row changed since`). Either write may have landed. Neither needs action: the server never sends it again, and the player sees the result on the next read of the game.

## Add an alarm subscription

Every alarm of a stage notifies the topic `mtg-server-<stage>-alarms`. The topic has no subscriber until one is set in context. The pipeline synthesizes with no `-c` flags, so pipeline stages read subscribers only from `infra/cdk.json`:

```json
{
  "context": {
    "alarmEmail": "ops@example.com",
    "alarmHttpsEndpoint": "https://example.com/sns/mtg-alarms"
  }
}
```

Commit the change to `main`; the pipeline updates itself and then every stage. The email address gets a confirmation message, and no alarm arrives until someone opens its link. An HTTPS endpoint has to confirm the SNS `SubscriptionConfirmation` message. For a standalone stack, `-c alarmEmail=...` on `cdk deploy` works too. `infra/README.md` has the details.

To send a test alarm to the subscribers:

```bash
aws cloudwatch set-alarm-state --alarm-name mtg-server-$STAGE-UnimplementedHits \
  --state-value ALARM --state-reason "Subscription test"
```

The alarm returns to OK at its next evaluation.

## Rotate the GitHub token

The pipeline's source action reads the token from the secret `mtg-server/github-token`. CloudFormation reads the secret only when it updates the source action, so a new secret value does nothing until the pipeline stack is deployed with a reference that changed.

1. Create a new token in GitHub with the scopes in the README's first-time setup.
2. Store it without putting it in the shell history:

   ```bash
   read -rs GITHUB_TOKEN
   aws secretsmanager put-secret-value --secret-id mtg-server/github-token \
     --secret-string "$GITHUB_TOKEN" --query VersionId --output text
   unset GITHUB_TOKEN
   ```

3. Deploy the pipeline stack with the version id that the last command printed:

   ```bash
   cd infra
   CDK_DEFAULT_ACCOUNT=<account> CDK_DEFAULT_REGION=us-east-1 \
     npx cdk deploy MtgServerPipeline -c githubTokenVersionId=<VersionId>
   ```

   The next self-mutation synthesizes without the version id, which reads the current version. That is the new token, so it is safe.

4. Release a change in the pipeline and check that the Source action succeeds.
5. Revoke the old token in GitHub.

## Adding gamma and prod to the pipeline

The pipeline deploys `test` and then `beta`, and it ends there. The service stack already gives gamma and prod the larger database, Multi-AZ, two tasks, deletion protection and the retained card bucket. Adding them would take:

- Accounts. Prod should live in an account separate from test and beta. Bootstrap it with `npx cdk bootstrap aws://<account>/us-east-1 --trust <pipeline account>`, and pass that `env` to the new `MtgServerStage`.
- The stage list. Add the stages to `PIPELINE_STAGES` in `infra/lib/pipeline-stack.ts`, with a `pipelines.ManualApprovalStep` as a `pre` step on prod.
- The post-deploy tests. The integration tests create games through the API. Decide whether that is acceptable on prod, or run a read-only smoke test (`/ping`, `GET /games`) there instead.
- A subscriber in `cdk.json` before prod takes traffic, so its alarms reach someone.
- No standalone copy. A standalone `MtgServer-gamma` or `MtgServer-prod` in the same account collides with the pipeline's copy, because the resource names are fixed. Delete a standalone stack before the pipeline deploys that stage.
- The two checks the roadmap still lists as open: the NLB ingress change on a deployed stage, and the first real run of the CI workflow.
- Cost. Gamma and prod each run an `r6g.large` Multi-AZ database and two NAT gateways.
