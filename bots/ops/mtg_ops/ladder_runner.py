"""Starts the ladders of a training step on an actor host and fits pool Elo when one ends."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass

from mtg_eval.records import GameRecord

from mtg_ops.clock import Clock
from mtg_ops.cloud import Cloud, CommandStatus, InstanceGoneError
from mtg_ops.ladder import (
    LADDER,
    LadderPlan,
    LadderSchedule,
    ladder_plan,
    ladder_script,
    ratings_key,
    results_prefix,
)
from mtg_ops.ladder_fit import PoolElo, RatingsEntry, fit_ratings, parquet_records
from mtg_ops.progress import POINTERS, checkpoint_summary, pointed_checkpoint
from mtg_ops.progress_log import append_line, read_lines
from mtg_ops.stack import FLEETS, STACK, Fleet
from mtg_ops.steps import PATHS


@dataclass(frozen=True)
class LadderRun:
    """What one ladder runs: the training run, its image and its actor processes."""

    run_id: str
    image_tag: str
    actor_processes: int


@dataclass(frozen=True)
class _InFlight:
    plan: LadderPlan
    instance_id: str
    command_id: str


class LadderRunner:
    def __init__(
        self,
        cloud: Cloud,
        clock: Clock,
        printer: Callable[[str], None],
        run: LadderRun,
        schedule: LadderSchedule,
    ) -> None:
        self.cloud = cloud
        self.clock = clock
        self.say = printer
        self.run = run
        self.schedule = schedule
        self._in_flight: _InFlight | None = None
        self._last_start = clock.now()
        self._last_update = 0

    def entries(self) -> list[RatingsEntry]:
        return [
            RatingsEntry.from_json(line)
            for line in read_lines(self.cloud, ratings_key(self.run.run_id))
        ]

    def latest_rating(self) -> PoolElo | None:
        entries = self.entries()
        return entries[-1].target_rating() if entries else None

    def tick(self) -> None:
        if self._in_flight is not None:
            self._poll(self._in_flight)
            return
        target = pointed_checkpoint(self.cloud, self.run.run_id, POINTERS.resume)
        if target is None:
            return
        earlier = [entry.target for entry in self.entries()]
        if target in earlier:
            return
        update = self._update(target)
        now = self.clock.now()
        if not self.schedule.due(now, update, self._last_start, self._last_update):
            return
        instances = self.cloud.describe_group(FLEETS[Fleet.ACTORS].asg_name).instance_ids
        online = self.cloud.online_instances(instances)
        host = next((instance for instance in instances if instance in online), None)
        if host is None:
            return
        plan = ladder_plan(target, earlier, self.run.actor_processes)
        script = ladder_script(self.run.run_id, plan, self.run.image_tag)
        try:
            command_id = self.cloud.send_command(host, script, LADDER.timeout_seconds)
        except InstanceGoneError as error:
            # A Spot interruption can end the host between the listing and the send. The ladder
            # tries again on the next tick, and training goes on.
            self.say(f"Ladder {plan.eval_id} did not start: {error}")
            return
        self._in_flight = _InFlight(plan, host, command_id)
        self._last_start = now
        self._last_update = update
        self.say(
            f"Ladder {plan.eval_id}: {plan.games} games against {', '.join(plan.opponents)} "
            f"on {host} as {command_id}"
        )

    def _update(self, checkpoint_id: str) -> int:
        summary = checkpoint_summary(self.cloud, self.run.run_id, checkpoint_id)
        return 0 if summary is None else summary.update

    def _poll(self, flight: _InFlight) -> None:
        result = self.cloud.command_result(flight.command_id, flight.instance_id)
        if not result.status.finished:
            return
        self._in_flight = None
        if LADDER.busy_message in result.stderr:
            self.say(
                f"Ladder {flight.plan.eval_id} did not start: {LADDER.busy_message}"
                f" ({flight.instance_id})."
            )
            return
        if result.status is not CommandStatus.SUCCESS:
            self.say(f"Ladder {flight.plan.eval_id} {result.status}: {result.stderr}")
            return
        uploaded = self.cloud.list_keys(results_prefix(self.run.run_id, flight.plan.eval_id))
        if len(uploaded) < flight.plan.processes:
            self.say(f"Ladder {flight.plan.eval_id} uploaded {len(uploaded)} result files.")
            return
        records = self._run_records()
        try:
            entry = fit_ratings(records, flight.plan.eval_id, flight.plan.target, self.clock.now())
        except ValueError as error:
            self.say(f"Ladder {flight.plan.eval_id} has no rating: {error}")
            return
        append_line(
            self.cloud, ratings_key(self.run.run_id), entry.to_json(), STACK.ladder_data_tag
        )
        self.say(f"Ladder {flight.plan.eval_id}: pool Elo {entry.target_rating().describe()}")

    def _run_records(self) -> list[GameRecord]:
        """Every ladder game of the run, so earlier targets keep their games in the fit."""
        records: list[GameRecord] = []
        for key in self.cloud.list_keys(PATHS.s3_ladder(self.run.run_id)):
            body = self.cloud.read_object(key) if key.endswith(LADDER.results_suffix) else None
            if body is not None:
                records += parquet_records(body)
        return records
