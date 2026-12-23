import pytest

from mtg_learner.retention import RETENTION, OnDisk, Pins, Prune, Retention, prune_plan

RUN = "run"
SMALL = Retention(states=1, recent=2, past_pool=1)
NO_PINS = Pins(latest=None, resume=None, tags=frozenset(), past_pool=())


def _id(update: int) -> str:
    return f"{RUN}-u{update:08d}"


def _disk(policy_only: range, full: tuple[int, ...] = ()) -> list[OnDisk]:
    updates = sorted({*policy_only, *full})
    return [OnDisk(_id(update), update, update in full) for update in updates]


def test_the_newest_checkpoints_stay_and_older_ones_go() -> None:
    plan = prune_plan(_disk(range(5)), NO_PINS, SMALL)
    assert plan == {_id(0): Prune.REMOVE, _id(1): Prune.REMOVE, _id(2): Prune.REMOVE}


def test_the_resume_point_and_the_newest_full_ones_keep_their_state() -> None:
    disk = _disk(range(10), full=(0, 3, 6))
    pins = Pins(latest=_id(9), resume=_id(3), tags=frozenset(), past_pool=())
    plan = prune_plan(disk, pins, SMALL)
    assert _id(3) not in plan and _id(6) not in plan
    assert plan[_id(0)] is Prune.REMOVE


def test_a_full_checkpoint_kept_for_its_policy_drops_its_state() -> None:
    disk = _disk(range(10), full=(2, 5, 8))
    pins = Pins(latest=_id(9), resume=_id(8), tags=frozenset({_id(2)}), past_pool=(_id(5),))
    plan = prune_plan(disk, pins, SMALL)
    assert plan[_id(2)] is Prune.DROP_STATE
    assert plan[_id(5)] is Prune.DROP_STATE
    assert _id(8) not in plan


def test_only_the_newest_past_pool_entries_stay_on_disk() -> None:
    disk = _disk(range(10), full=(1, 4, 7))
    pins = Pins(latest=_id(9), resume=_id(7), tags=frozenset(), past_pool=(_id(1), _id(4)))
    plan = prune_plan(disk, pins, SMALL)
    assert plan[_id(1)] is Prune.REMOVE
    assert plan[_id(4)] is Prune.DROP_STATE


def test_a_pinned_latest_outside_the_recent_window_stays() -> None:
    pins = Pins(latest=_id(0), resume=None, tags=frozenset(), past_pool=())
    assert _id(0) not in prune_plan(_disk(range(5)), pins, SMALL)


def test_a_pointer_to_a_checkpoint_not_on_disk_changes_nothing() -> None:
    pins = Pins(latest=_id(99), resume=_id(98), tags=frozenset({_id(97)}), past_pool=(_id(96),))
    plan = prune_plan(_disk(range(5)), pins, SMALL)
    assert set(plan) == {_id(0), _id(1), _id(2)}


def test_the_working_set_has_a_fixed_size_however_long_the_run_is() -> None:
    tags = 3
    updates = 5_000
    full = tuple(range(0, updates, 15))
    past_pool = tuple(_id(update) for update in full[::4])
    pins = Pins(_id(updates - 1), _id(full[-1]), frozenset({_id(full[10])}), past_pool)
    disk = _disk(range(updates), full)
    plan = prune_plan(disk, pins)
    kept = [checkpoint for checkpoint in disk if plan.get(checkpoint.checkpoint_id) is None]
    states = [checkpoint for checkpoint in kept if checkpoint.full]
    policies = [
        checkpoint for checkpoint in disk if plan.get(checkpoint.checkpoint_id) is not Prune.REMOVE
    ]
    assert len(states) <= RETENTION.max_states
    assert len(policies) <= RETENTION.max_directories(tags)


def test_a_retention_count_below_one_is_refused() -> None:
    with pytest.raises(ValueError, match="past_pool"):
        Retention(states=1, recent=1, past_pool=0)
