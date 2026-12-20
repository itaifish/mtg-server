"""The Experiment 1 steps (spec section 2): what each one runs, where, and what it may cost.

Expected costs are the spec's table, except Steps 3 to 5, which come from the toy gate's measured
actor speeds (0.354 purposeful cloning games and 1.0 self-play games per core-second, 100.6 and
105.1 decisions per seat) with the spec's L4 rates and prices. Both fleets bill for the whole step,
which lasts as long as the slower of the actors and the GPU. Step 6a moved by under 20%, so it
keeps the spec's value. Cumulative caps come from the kill-rule report, so the gate
that refuses a step and the report that judges it read one table. The run arguments are the
command lines that the host units pass to `mtg-learner`, `mtg-bot infer` and `mtg-bot actor`.
"""

from __future__ import annotations

from dataclasses import dataclass
from enum import StrEnum
from types import MappingProxyType
from typing import Final

from mtg_eval.report.kill_rules import KILL, STEP_CAPS

from mtg_ops.stack import STACK, Fleet


class StepId(StrEnum):
    BUILD = "0"
    DEPLOY = "1"
    BENCH = "2"
    CLONE = "3"
    PPO_1M = "4"
    PPO_2M = "5"
    PROBES = "6a"
    EVAL = "6b"
    REPORT = "7"


class StepKind(StrEnum):
    """LOCAL runs on the Cloud Desktop. VERIFY checks the deployed stack and launches nothing."""

    LOCAL = "local"
    VERIFY = "verify"
    BENCH = "bench"
    TRAIN = "train"
    TEARDOWN = "teardown"


class Tag(StrEnum):
    BC_FINAL = "bc-final"
    MILESTONE_1M = "milestone-1M"
    MILESTONE_2M = "milestone-2M"


@dataclass(frozen=True)
class _Paths:
    mtg_bot: str = "/usr/local/bin/mtg-bot"
    runs: str = f"{STACK.data_dir}/runs"

    def checkpoints(self, run_id: str) -> str:
        return f"{self.runs}/{run_id}/checkpoints"

    def checkpoint(self, run_id: str, checkpoint_id: str) -> str:
        return f"{self.checkpoints(run_id)}/{checkpoint_id}"

    def s3_checkpoints(self, run_id: str) -> str:
        """The S3 prefix the GPU host pushes the run's checkpoint directory to."""
        return f"runs/{run_id}/checkpoints"


PATHS: Final = _Paths()


@dataclass(frozen=True)
class _Runs:
    clone: str = "exp1-bc"
    main: str = "exp1-ppo"
    probe_prefix: str = "exp1-probe"
    games_per_proc: int = 128


RUNS: Final = _Runs()


@dataclass(frozen=True)
class WarmStart:
    """The checkpoint a training run starts from: a tag in another run."""

    run_id: str
    tag: Tag


@dataclass(frozen=True)
class _Ppo:
    """The PPO settings that size the actors' throttle. A throttled run passes `update_batch`
    to the learner, so the learner and the throttle read the same batch."""

    update_batch: int = 131_072
    # Each actor may hold this many update batches, split across the actors, as the toy gate
    # does. The learner then reads episodes well inside `ppo.max_lag`, and the paused actors
    # still leave a full update batch to read.
    unread_batches: int = 2


PPO: Final = _Ppo()


@dataclass(frozen=True)
class _GameRows:
    """The rows one game writes, which the throttle counts a game in flight as until the actor
    has finished a game. The toy gate's self-play stage wrote 102,492 rows over 498 games."""

    selfplay: int = 206
    # A probe records only the seat that plays the probe deck.
    probe: int = 103


GAME_ROWS: Final = _GameRows()


@dataclass(frozen=True)
class Throttle:
    """How far an actor of a PPO run may run ahead of the learner."""

    expected_game_rows: int

    def max_unread_rows(self, actors: int) -> int:
        return PPO.unread_batches * PPO.update_batch // actors


@dataclass(frozen=True)
class Training:
    run_id: str
    learner: tuple[str, ...]
    target_games: int
    actor: tuple[str, ...]
    warm_start: WarmStart | None = None
    opponent: WarmStart | None = None
    throttle: Throttle | None = None


@dataclass(frozen=True)
class Step:
    id: StepId
    title: str
    kind: StepKind
    expected_cost: float
    wall_hours: float
    fleets: MappingProxyType[Fleet, int]
    training: Training | None = None

    @property
    def cumulative_cap(self) -> float:
        """The most the run may have spent when this step ends, as kill rule K4 reads it."""
        return STEP_CAPS[self.id.value]

    @property
    def launches(self) -> bool:
        return any(count > 0 for count in self.fleets.values())


@dataclass(frozen=True)
class _Budget:
    hard_cap: float = KILL.hard_stop_dollars
    fixed_costs: float = 5.0


BUDGET: Final = _Budget()

_NO_FLEETS: Final = MappingProxyType(dict.fromkeys(Fleet, 0))
_TRAIN_FLEETS: Final = MappingProxyType({Fleet.GPU: 1, Fleet.BENCH_L40S: 0, Fleet.ACTORS: 2})
_BENCH_FLEETS: Final = MappingProxyType({Fleet.GPU: 1, Fleet.BENCH_L40S: 1, Fleet.ACTORS: 1})

_PURPOSEFUL: Final = ("--policy", "purposeful", "--games-per-proc", str(RUNS.games_per_proc))
_REMOTE: Final = ("--policy", "remote", "--games-per-proc", str(RUNS.games_per_proc))
_PARITY: Final = ("--parity-binary", PATHS.mtg_bot)
_SELFPLAY_THROTTLE: Final = Throttle(GAME_ROWS.selfplay)

# The player label prefix `mtg-bot` reads, as in `checkpoint:<checkpoint id>`.
CHECKPOINT_OPPONENT: Final = "checkpoint"

GAMES: Final = MappingProxyType({"1M": 1_000_000, "2M": 2_000_000, "probe": 200_000})

STEPS: Final = MappingProxyType(
    {
        step.id: step
        for step in (
            Step(
                StepId.BUILD,
                "Build, toy gate, oracle, leak and parity tests",
                StepKind.LOCAL,
                0.0,
                0.0,
                _NO_FLEETS,
            ),
            Step(
                StepId.DEPLOY,
                "Check the deployed stack and the pushed images",
                StepKind.VERIFY,
                0.5,
                1.0,
                _NO_FLEETS,
            ),
            Step(
                StepId.BENCH,
                "Benchmark learner and inference on L4 and L40S, actors on c8g",
                StepKind.BENCH,
                3.0,
                3.0,
                _BENCH_FLEETS,
            ),
            Step(
                StepId.CLONE,
                "Behavior cloning on 1M purposeful-bot games",
                StepKind.TRAIN,
                21.0,
                24.5,
                _TRAIN_FLEETS,
                Training(RUNS.clone, ("bc", *_PARITY), GAMES["1M"], _PURPOSEFUL),
            ),
            Step(
                StepId.PPO_1M,
                "PPO from the clone to 1M self-play games",
                StepKind.TRAIN,
                7.8,
                9.2,
                _TRAIN_FLEETS,
                Training(
                    RUNS.main,
                    ("ppo", *_PARITY),
                    GAMES["1M"],
                    _REMOTE,
                    warm_start=WarmStart(RUNS.clone, Tag.BC_FINAL),
                    throttle=_SELFPLAY_THROTTLE,
                ),
            ),
            Step(
                StepId.PPO_2M,
                "PPO from 1M to 2M self-play games",
                StepKind.TRAIN,
                7.8,
                9.2,
                _TRAIN_FLEETS,
                Training(
                    RUNS.main,
                    ("ppo", *_PARITY),
                    GAMES["2M"],
                    _REMOTE,
                    throttle=_SELFPLAY_THROTTLE,
                ),
            ),
            Step(
                StepId.PROBES,
                "Eight probes of 200k games, warm-started from the milestones",
                StepKind.TRAIN,
                11.6,
                15.0,
                _TRAIN_FLEETS,
            ),
            Step(
                StepId.EVAL,
                "Uplift, probe and Elo evaluation games",
                StepKind.LOCAL,
                0.0,
                3.0,
                _NO_FLEETS,
            ),
            Step(
                StepId.REPORT,
                "Report, and scale the fleet to zero",
                StepKind.TEARDOWN,
                0.0,
                1.0,
                _NO_FLEETS,
            ),
        )
    }
)

STEP_ORDER: Final = tuple(STEPS)


@dataclass(frozen=True)
class Probe:
    """One best-response probe (spec section 1). `cells` are the seat-cells it plays."""

    name: str
    deck: str
    cells: tuple[str, ...]
    milestone: Tag


_STORM: Final = "ruby-storm"
_GORYOS: Final = "esper-goryos"


def _cell(play: str, draw: str) -> str:
    """A seat-cell as `mtg-bot actor --cell` reads it, `<play deck>/<draw deck>`."""
    return f"{play}/{draw}"


# The actor plays the probe in every seat of these cells that holds its deck, so a non-mirror
# probe lists both orders and a mirror probe lists its one cell.
_PROBE_SIDES: Final = (
    ("storm", _STORM, (_cell(_STORM, _GORYOS), _cell(_GORYOS, _STORM))),
    ("goryos", _GORYOS, (_cell(_GORYOS, _STORM), _cell(_STORM, _GORYOS))),
    ("storm-mirror", _STORM, (_cell(_STORM, _STORM),)),
    ("goryos-mirror", _GORYOS, (_cell(_GORYOS, _GORYOS),)),
)
_MILESTONE_NAMES: Final = MappingProxyType({Tag.MILESTONE_1M: "1m", Tag.MILESTONE_2M: "2m"})

PROBES: Final = tuple(
    Probe(f"{side}-{_MILESTONE_NAMES[milestone]}", deck, cells, milestone)
    for milestone in _MILESTONE_NAMES
    for side, deck, cells in _PROBE_SIDES
)


def probe_training(probe: Probe) -> Training:
    pilot = WarmStart(RUNS.main, probe.milestone)
    cells = [arg for cell in probe.cells for arg in ("--cell", cell)]
    actor = (*_REMOTE, "--mode", "probe", "--probe-deck", probe.deck, *cells)
    return Training(
        run_id=f"{RUNS.probe_prefix}-{probe.name}",
        learner=("ppo", *_PARITY),
        target_games=GAMES["probe"],
        actor=actor,
        warm_start=pilot,
        opponent=pilot,
        throttle=Throttle(GAME_ROWS.probe),
    )


def probe_opponent(checkpoint_id: str) -> tuple[str, ...]:
    """The actor flags that freeze a probe's opponent at `checkpoint_id`."""
    return ("--probe-opponent", f"{CHECKPOINT_OPPONENT}:{checkpoint_id}")


def actor_processes(fleets: MappingProxyType[Fleet, int]) -> int:
    """The `mtg-bot actor` processes a step runs across its actor hosts."""
    return fleets[Fleet.ACTORS] * STACK.actor_processes_per_host


def probe_cost(step: Step) -> float:
    return step.expected_cost / len(PROBES)
