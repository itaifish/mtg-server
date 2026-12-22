"""Starting, watching, finishing and stopping the Experiment 1 steps."""

from __future__ import annotations

from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from datetime import datetime, timedelta
from enum import IntEnum
from typing import Final

from mtg_ops.bench_scripts import BENCH_HOSTS, bench_prefix, bench_script
from mtg_ops.capacity import GpuCapacity
from mtg_ops.caps import check_caps
from mtg_ops.clock import Clock
from mtg_ops.cloud import Cloud, CommandStatus
from mtg_ops.gpu_memory import TRAINING_GPU, infer_flags, learner_flags
from mtg_ops.ladder_runner import LadderRun
from mtg_ops.ledger import FILES, Active, Ledger
from mtg_ops.monitor import MonitoredStep, TrainingMonitor
from mtg_ops.nat import NatGatewayFailedError, NatGateways
from mtg_ops.progress import accepted_games, tag_checkpoint
from mtg_ops.progress_log import ProgressLog
from mtg_ops.replicates import MAIN_PLAN, MEASURED_U
from mtg_ops.run_config import Restore, RunConfig
from mtg_ops.stack import FLEETS, STACK, Fleet, Repository
from mtg_ops.steps import (
    BUDGET,
    PATHS,
    PPO,
    PROBES,
    STEP_ORDER,
    STEPS,
    Probe,
    Step,
    StepId,
    StepKind,
    Throttle,
    Training,
    actor_processes,
    probe_cost,
    probe_opponent,
    probe_training,
)
from mtg_ops.usage import build_usage, usage_entry
from mtg_ops.waits import WaitTimeoutError

Printer = Callable[[str], None]


class Exit(IntEnum):
    OK = 0
    FAILED = 1
    REFUSED = 2
    NEEDS_YES = 3
    CAP_STOP = 4


@dataclass(frozen=True)
class _Timing:
    poll_seconds: float = 15.0
    health_timeout_seconds: float = 1200.0
    drain_timeout_seconds: float = 600.0
    command_poll_seconds: float = 60.0
    spend_lookback: timedelta = timedelta(minutes=45)
    watch_seconds: float = 300.0


TIMING: Final = _Timing()

# The step kinds whose start checks the active step, the running groups and the spend caps.
GATED: Final = frozenset({StepKind.VERIFY, StepKind.BENCH, StepKind.TRAIN})
# Hosts in these steps pull the images by tag and restart until the pull works, so a wrong tag
# bills the fleets for nothing.
LAUNCHES_IMAGES: Final = frozenset({StepKind.BENCH, StepKind.TRAIN})
# `advance` moves through the steps that run on AWS and ends with the teardown. The Cloud
# Desktop steps and the deploy check are started by name.
ADVANCES_TO: Final = frozenset({StepKind.BENCH, StepKind.TRAIN, StepKind.TEARDOWN})


@dataclass(frozen=True)
class StartRequest:
    step: StepId
    image_tag: str
    yes: bool
    probe: str | None = None
    expected_cost: float | None = None


@dataclass(frozen=True)
class _BenchCommand:
    instance_id: str
    command_id: str
    names: tuple[str, ...]
    prefix: str


class Controller:
    def __init__(self, cloud: Cloud, ledger: Ledger, clock: Clock, printer: Printer) -> None:
        self.cloud = cloud
        self.ledger = ledger
        self.clock = clock
        self.say = printer
        self.nat = NatGateways(cloud, clock, printer)
        self.capacity = GpuCapacity(cloud, clock, printer)

    def plan(self) -> Exit:
        self.say("step  expected  cap      hours  launches  work")
        for step in STEPS.values():
            self.say(
                f"{step.id:<5} ${step.expected_cost:>6.2f}  ${step.cumulative_cap:>6.2f}"
                f"  {step.wall_hours:>5.1f}  {'yes' if step.launches else 'no':<8}  {step.title}"
            )
        self.say(f"fixed costs about ${BUDGET.fixed_costs:.2f}, hard stop ${BUDGET.hard_cap:.2f}")
        self.say("probes for 6a: " + ", ".join(probe.name for probe in PROBES))
        plan = "none, K1 stops the run" if MAIN_PLAN is None else MAIN_PLAN.describe()
        self.say(f"main training at U = ${MEASURED_U:.2f}: {plan}")
        return Exit.OK

    def status(self) -> Exit:
        run = self.cloud.get_run()
        self.say(f"run parameter: {run.to_json()}")
        self.say(f"inference endpoint: {self.cloud.get_infer_endpoint()}")
        for fleet, spec in FLEETS.items():
            group = self.cloud.describe_group(spec.asg_name)
            self.say(
                f"{fleet}: desired {group.desired}, healthy {group.healthy_in_service}, "
                f"instances {len(group.instance_ids)}"
            )
        gpu = FLEETS[Fleet.GPU].asg_name
        self.say(f"{Fleet.GPU} purchase: {self.cloud.purchase(gpu)}")
        gateways = [gateway for gateway in self.cloud.nat_gateways() if gateway.state.live]
        self.say(
            "NAT gateways: "
            + (", ".join(f"{item.nat_gateway_id} {item.state}" for item in gateways) or "none")
        )
        self.say(f"spend meter: {self._describe_spend(self._spend())}")
        active = self.ledger.active()
        self.say("active step: none" if active is None else f"active step: {self._name(active)}")
        if not run.is_idle:
            games = accepted_games(self.cloud, run.run_id)
            self.say(f"learner games in {run.run_id}: {'none yet' if games is None else games}")
        return Exit.OK

    def start(self, request: StartRequest) -> Exit:
        step = STEPS[request.step]
        probe = self._probe(step, request.probe)
        if step.kind is StepKind.TRAIN and step.training is None and probe is None:
            self.say(f"Step {step.id} needs --probe, one of: {self._probe_names()}")
            return Exit.REFUSED
        expected = self._expected(step, probe, request.expected_cost)
        self.say(
            f"Step {step.id}{'' if probe is None else ' probe ' + probe.name}: {step.title}. "
            f"Expected cost ${expected:.2f}, wall time about {step.wall_hours:.1f} h, "
            f"cumulative cap ${step.cumulative_cap:.2f}."
        )
        refusal = self._refusal(step, expected, request.yes) if step.kind in GATED else None
        if refusal is not None:
            return refusal
        missing = self._missing_images(request.image_tag) if step.kind in LAUNCHES_IMAGES else []
        if missing:
            self.say(f"Missing images for tag {request.image_tag}: {', '.join(missing)}")
            return Exit.REFUSED
        handlers: Mapping[StepKind, Callable[[], Exit]] = {
            StepKind.LOCAL: self._local,
            StepKind.TEARDOWN: self.stop,
            StepKind.VERIFY: lambda: self._verify(request.image_tag),
            StepKind.BENCH: lambda: self._bench(step, request.image_tag),
            StepKind.TRAIN: lambda: self._train(step, probe, request.image_tag),
        }
        return handlers[step.kind]()

    def _local(self) -> Exit:
        self.say("This step runs on the Cloud Desktop. run.py starts nothing for it.")
        return Exit.OK

    def watch(self) -> Exit:
        """Polls until the active training step reaches its target, then finishes it. Stops
        everything when the spend meter passes the step's cumulative cap or the hard stop."""
        active = self.ledger.active()
        if active is None:
            self.say("No step is active.")
            return Exit.REFUSED
        step = STEPS[active.step]
        training = self._active_training(active)
        cap = min(step.cumulative_cap, BUDGET.hard_cap)
        monitor = None if training is None else self._monitor(step, active, training)
        while True:
            spend = self._spend()
            if spend is not None and spend >= cap:
                self.say(f"Spend ${spend:.2f} reached the cap of ${cap:.2f}. Stopping everything.")
                self.stop()
                return Exit.CAP_STOP
            games = None if training is None else accepted_games(self.cloud, training.run_id)
            self.say(
                f"{self.clock.now().isoformat()} step {self._name(active)}: "
                f"spend {self._describe_spend(spend)}, learner games "
                f"{'none yet' if games is None else games}"
                + ("" if training is None else f" of {training.target_games}")
            )
            if training is not None and games is not None and games >= training.target_games:
                self.say("The learner reached the step's target.")
                return self.finish()
            if monitor is not None:
                monitor.tick()
            self.clock.sleep(TIMING.watch_seconds)

    def _monitor(self, step: Step, active: Active, training: Training) -> TrainingMonitor:
        run = LadderRun(
            training.run_id, self.cloud.get_run().image_tag, actor_processes(step.fleets)
        )
        return TrainingMonitor(
            self.cloud, self.clock, self.say, MonitoredStep(self._name(active), run), self._spend
        )

    def progress(self, run_id: str | None, count: int) -> Exit:
        """Prints the newest progress records of a run, the current run by default."""
        chosen = self.cloud.get_run().run_id if run_id is None else run_id
        if chosen == STACK.idle_run_id:
            self.say("No run is set. Pass --run.")
            return Exit.REFUSED
        records = ProgressLog(self.cloud, self.say).latest(chosen, count)
        if not records:
            self.say(f"{chosen} has no progress records yet.")
        for record in records:
            self.say(record.summary())
        return Exit.OK

    def finish(self) -> Exit:
        """Records the step's usage and spend, then scales its groups to zero."""
        active = self.ledger.active()
        if active is None:
            self.say("No step is active.")
            return Exit.REFUSED
        step = STEPS[active.step]
        self._record_usage(active, step)
        self._scale(dict.fromkeys(step.fleets, 0))
        self.cloud.put_run(RunConfig.idle())
        spend = self._spend()
        if spend is not None:
            self.ledger.record_spend(step.id, spend)
        self.say(f"Step {self._name(active)} finished. Spend {self._describe_spend(spend)}.")
        self.ledger.clear_active()
        self._wait_drained(fleet for fleet, count in step.fleets.items() if count > 0)
        self.nat.down()
        return Exit.OK

    def advance(self, image_tag: str, yes: bool) -> Exit:
        """Finishes the active step and starts the next one: the next probe within 6a."""
        active = self.ledger.active()
        current = self._last_finished() if active is None else active.step
        if active is not None:
            finished = self.finish()
            if finished is not Exit.OK:
                return finished
        following = self._next(current)
        if following is None:
            self.say("Every step has finished.")
            return Exit.OK
        step_id, probe = following
        return self.start(StartRequest(step_id, image_tag, yes, probe))

    def stop(self) -> Exit:
        """Scales every group to zero first, then idles the run, then records what it can."""
        self._scale(dict.fromkeys(Fleet, 0))
        self.cloud.put_run(RunConfig.idle())
        active = self.ledger.active()
        if active is not None:
            spend = self._spend()
            if spend is not None:
                self.ledger.record_spend(active.step, spend)
            self.ledger.clear_active()
        self.say("Every group is set to 0 and the run parameter is idle.")
        failed = False
        try:
            self._wait_drained(Fleet)
        except WaitTimeoutError as error:
            self.say(str(error))
            failed = True
        finally:
            failed = not self._nat_down() or failed
        return Exit.FAILED if failed else Exit.OK

    def _nat_down(self) -> bool:
        try:
            self.nat.down()
        except (WaitTimeoutError, NatGatewayFailedError) as error:
            self.say(f"{error} The NAT reaper Lambda deletes a leftover gateway and its address.")
            return False
        return True

    def _refusal(self, step: Step, expected: float, yes: bool) -> Exit | None:
        active = self.ledger.active()
        if active is not None:
            self.say(f"Step {self._name(active)} is still active. Finish or stop it first.")
            return Exit.REFUSED
        running = [
            fleet
            for fleet, spec in FLEETS.items()
            if self.cloud.describe_group(spec.asg_name).desired > 0
        ]
        if running:
            self.say(f"Groups still running: {', '.join(running)}. Run stop first.")
            return Exit.REFUSED
        return self._spend_refusal(step, expected, yes)

    def _spend_refusal(self, step: Step, expected: float, yes: bool) -> Exit | None:
        spend = self._spend()
        if spend is None and not step.launches:
            self.say("The spend meter has no datapoint yet.")
            return None
        if spend is None:
            minutes = int(TIMING.spend_lookback.total_seconds() // 60)
            self.say(
                f"The spend meter has no datapoint in the last {minutes} minutes, so the cap "
                "cannot be checked. It runs every 15 minutes after the deploy."
            )
            return Exit.REFUSED
        check = check_caps(step, spend, expected)
        self.say(f"Cap check: {check.describe()}.")
        if not check.allowed:
            self.say(f"Refusing to start step {step.id}.")
            return Exit.REFUSED
        if step.launches and not yes:
            self.say(f"Step {step.id} launches instances and spends money. Add --yes to start it.")
            return Exit.NEEDS_YES
        return None

    def _missing_images(self, image_tag: str) -> list[str]:
        return [repo for repo in Repository if not self.cloud.image_exists(repo, image_tag)]

    def _verify(self, image_tag: str) -> Exit:
        missing = self._missing_images(image_tag)
        for fleet, spec in FLEETS.items():
            group = self.cloud.describe_group(spec.asg_name)
            self.say(f"{fleet}: {spec.asg_name} exists, desired {group.desired}")
        run = self.cloud.get_run()
        self.say(f"run parameter: {run.to_json()}")
        if missing:
            self.say(f"Missing images for tag {image_tag}: {', '.join(missing)}")
            return Exit.FAILED
        self.say(f"Every image has tag {image_tag}.")
        return Exit.OK

    def _bench(self, step: Step, image_tag: str) -> Exit:
        started = self.clock.now()
        self.ledger.set_active(Active(step.id, started))
        self.cloud.put_run(RunConfig.idle())
        self.nat.up()
        self._scale(step.fleets)
        hosts = self._wait_healthy(step.fleets)
        self._wait_online(hosts.values())
        day = started.strftime(FILES.date_format)
        commands: dict[Fleet, _BenchCommand] = {}
        for fleet, instance_id in hosts.items():
            instance_type = self._instance_type(fleet, instance_id)
            script, names = bench_script(fleet, instance_type, day, image_tag)
            command_id = self.cloud.send_command(
                instance_id, script, BENCH_HOSTS[fleet].timeout_seconds
            )
            commands[fleet] = _BenchCommand(
                instance_id, command_id, names, bench_prefix(day, instance_type)
            )
            self.say(f"{fleet}: benchmark sent to {instance_id} as {command_id}")
        failed = self._collect_bench(started, commands)
        self.finish()
        return Exit.FAILED if failed else Exit.OK

    def _collect_bench(self, day: datetime, commands: dict[Fleet, _BenchCommand]) -> list[Fleet]:
        pending = dict(commands)
        failed: list[Fleet] = []
        while pending:
            for fleet, command in list(pending.items()):
                result = self.cloud.command_result(command.command_id, command.instance_id)
                if not result.status.finished:
                    continue
                del pending[fleet]
                self.say(f"{fleet}: benchmark {result.status}")
                if result.stderr:
                    self.say(f"{fleet} log tail:\n{result.stderr}")
                saved = self._save_bench(day, command.prefix)
                lost = sorted(set(command.names) - saved)
                if lost:
                    self.say(f"{fleet}: no output for {', '.join(lost)}")
                if result.status is not CommandStatus.SUCCESS or lost:
                    failed.append(fleet)
            if pending:
                self.clock.sleep(TIMING.command_poll_seconds)
        return failed

    def _save_bench(self, day: datetime, prefix: str) -> set[str]:
        """Downloads every file a host uploaded. Returns their names."""
        saved: set[str] = set()
        for key in self.cloud.list_keys(prefix):
            body = self.cloud.read_object(key)
            if body is None:
                continue
            name = key.removeprefix(prefix)
            path = self.ledger.write_bench(day, name, body.decode(errors="replace"))
            self.say(f"saved {path}")
            saved.add(name)
        return saved

    def _train(self, step: Step, probe: Probe | None, tag: str) -> Exit:
        training = step.training if probe is None else probe_training(probe)
        if training is None:
            raise AssertionError(f"step {step.id} has no training run")
        warm = None
        if training.warm_start is not None:
            source = training.warm_start
            warm = tag_checkpoint(self.cloud, source.run_id, source.tag)
            if warm is None:
                self.say(f"{source.run_id} has no {source.tag} tag in S3 yet.")
                return Exit.REFUSED
        run = training_run(training, actor_processes(step.fleets), tag, warm)
        self.ledger.set_active(
            Active(step.id, self.clock.now(), None if probe is None else probe.name)
        )
        self.cloud.put_run(run)
        self.nat.up()
        self.capacity.prefer_spot()
        self._scale(step.fleets)
        self._wait_healthy(step.fleets, self.capacity.check)
        self._wait_endpoint()
        self.say(f"Step {step.id} is running as {run.run_id}. Follow it with `run.py watch`.")
        return Exit.OK

    def _scale(self, fleets: Mapping[Fleet, int]) -> None:
        for fleet, desired in fleets.items():
            self.cloud.set_desired(FLEETS[fleet].asg_name, desired)

    def _wait_healthy(
        self, fleets: Mapping[Fleet, int], on_poll: Callable[[], None] | None = None
    ) -> dict[Fleet, str]:
        """Waits for each group to reach its desired healthy count; returns one instance each.
        `on_poll` runs before each wait, such as the GPU group's On-Demand fallback."""
        wanted = {fleet: count for fleet, count in fleets.items() if count > 0}
        deadline = self.clock.now() + timedelta(seconds=TIMING.health_timeout_seconds)
        while True:
            states = {fleet: self.cloud.describe_group(FLEETS[fleet].asg_name) for fleet in wanted}
            if all(states[fleet].healthy_in_service >= count for fleet, count in wanted.items()):
                return {fleet: state.instance_ids[0] for fleet, state in states.items()}
            if on_poll is not None:
                on_poll()
            self._tick(deadline, "the groups to report healthy instances")

    def _instance_type(self, fleet: Fleet, instance_id: str) -> str:
        records = self.cloud.group_instances(FLEETS[fleet].asg_name)
        record = next((record for record in records if record.instance_id == instance_id), None)
        if record is None:
            raise LookupError(f"{fleet}: {instance_id} is not a running instance of the group")
        self.say(f"{fleet}: {instance_id} is a {record.instance_type}")
        return record.instance_type

    def _wait_online(self, instance_ids: Iterable[str]) -> None:
        ids = tuple(instance_ids)
        deadline = self.clock.now() + timedelta(seconds=TIMING.health_timeout_seconds)
        while self.cloud.online_instances(ids) != set(ids):
            self._tick(deadline, "the SSM agents to come online")

    def _wait_endpoint(self) -> None:
        deadline = self.clock.now() + timedelta(seconds=TIMING.health_timeout_seconds)
        while self.cloud.get_infer_endpoint() == STACK.idle_endpoint:
            self._tick(deadline, "the GPU host to publish its inference endpoint")

    def _wait_drained(self, fleets: Iterable[Fleet]) -> None:
        deadline = self.clock.now() + timedelta(seconds=TIMING.drain_timeout_seconds)
        names = [FLEETS[fleet].asg_name for fleet in fleets]
        while any(self.cloud.describe_group(name).instance_ids for name in names):
            self._tick(deadline, "the groups to terminate their instances")
        self.say("Every group has terminated its instances.")

    def _tick(self, deadline: datetime, what: str) -> None:
        if self.clock.now() >= deadline:
            raise WaitTimeoutError(f"Timed out waiting for {what}.")
        self.clock.sleep(TIMING.poll_seconds)

    def _record_usage(self, active: Active, step: Step) -> None:
        now = self.clock.now()
        entries = []
        for fleet, count in step.fleets.items():
            if count == 0:
                continue
            for record in self.cloud.group_instances(FLEETS[fleet].asg_name):
                spot = self.cloud.spot_price(record.instance_type, record.availability_zone, now)
                entries.append(usage_entry(record, active.started, now, spot))
        usage = build_usage(entries, active.started, now)
        path = self.ledger.write_usage(step.id, active.probe, usage)
        self.say(f"usage ${usage.dollars():.2f} over {len(entries)} instances, saved {path}")

    def _spend(self) -> float | None:
        now = self.clock.now()
        return self.cloud.estimated_spend(now - TIMING.spend_lookback, now)

    @staticmethod
    def _describe_spend(spend: float | None) -> str:
        return "no datapoint" if spend is None else f"${spend:.2f}"

    @staticmethod
    def _name(active: Active) -> str:
        return (
            active.step.value if active.probe is None else f"{active.step.value} ({active.probe})"
        )

    @staticmethod
    def _probe_names() -> str:
        return ", ".join(probe.name for probe in PROBES)

    def _probe(self, step: Step, name: str | None) -> Probe | None:
        if name is None:
            return None
        if step.id is not StepId.PROBES:
            raise ValueError(f"--probe applies to step {StepId.PROBES} only")
        return self._probe_named(name)

    def _probe_named(self, name: str) -> Probe:
        by_name = {probe.name: probe for probe in PROBES}
        if name not in by_name:
            raise ValueError(f"unknown probe {name}; expected one of {self._probe_names()}")
        return by_name[name]

    @staticmethod
    def _expected(step: Step, probe: Probe | None, override: float | None) -> float:
        if override is not None:
            return override
        return step.expected_cost if probe is None else probe_cost(step)

    def _active_training(self, active: Active) -> Training | None:
        if active.probe is not None:
            return probe_training(self._probe_named(active.probe))
        return STEPS[active.step].training

    def _last_finished(self) -> StepId | None:
        finished = {str(entry["step"]) for entry in self.ledger.spend()}
        done = [step for step in STEP_ORDER if step.value in finished]
        return done[-1] if done else None

    def _next(self, current: StepId | None) -> tuple[StepId, str | None] | None:
        if current is StepId.PROBES:
            remaining = [
                probe
                for probe in PROBES
                if not self.ledger.usage_path(StepId.PROBES, probe.name).exists()
            ]
            if remaining:
                return StepId.PROBES, remaining[0].name
        index = -1 if current is None else STEP_ORDER.index(current)
        later = [step for step in STEP_ORDER[index + 1 :] if STEPS[step].kind in ADVANCES_TO]
        if not later:
            return None
        following = later[0]
        return following, PROBES[0].name if following is StepId.PROBES else None


def throttle_args(throttle: Throttle, actors: int) -> tuple[list[str], list[str]]:
    """The learner and actor flags that keep `actors` actors from running ahead of the
    learner."""
    learner = ["--set", f"ppo.update_batch={PPO.update_batch}"]
    actor = [
        "--max-unread-rows",
        str(throttle.max_unread_rows(actors)),
        "--expected-game-rows",
        str(throttle.expected_game_rows),
    ]
    return learner, actor


def training_run(
    training: Training, actors: int, image_tag: str, warm_checkpoint: str | None
) -> RunConfig:
    """The run parameter for a training step that runs `actors` actor processes. A warm-start
    checkpoint is restored into this run's checkpoint directory, where the learner starts from it
    and, for a probe, the inference service serves it as the frozen opponent."""
    learner: list[str] = [
        *training.learner,
        *learner_flags(TRAINING_GPU),
        "--target-games",
        str(training.target_games),
    ]
    actor: list[str] = list(training.actor)
    if training.throttle is not None:
        learner_throttle, actor_throttle = throttle_args(training.throttle, actors)
        learner += learner_throttle
        actor += actor_throttle
    restore: tuple[Restore, ...] = ()
    if training.warm_start is not None and warm_checkpoint is not None:
        learner += ["--init-from", PATHS.checkpoint(training.run_id, warm_checkpoint)]
        restore = (Restore(training.warm_start.run_id, warm_checkpoint),)
        if training.opponent is not None:
            actor += probe_opponent(warm_checkpoint)
    return RunConfig(
        run_id=training.run_id,
        image_tag=image_tag,
        learner_args=tuple(learner),
        infer_args=(
            "--checkpoints",
            PATHS.checkpoints(training.run_id),
            *infer_flags(TRAINING_GPU),
        ),
        actor_args=tuple(actor),
        restore=restore,
    )
