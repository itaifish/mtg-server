from mtg_ops.run_config import Restore, RunConfig


def test_run_config_round_trips_and_reads_a_run_without_restore() -> None:
    run = RunConfig(
        "exp1-ppo",
        "abc",
        ("ppo",),
        ("--checkpoints", "x"),
        ("--policy",),
        (Restore("exp1-bc", "c1"),),
    )
    assert RunConfig.from_json(run.to_json()) == run
    bare = '{"run_id":"none","image_tag":"none","learner_args":[],"infer_args":[],"actor_args":[]}'
    assert RunConfig.from_json(bare).is_idle
