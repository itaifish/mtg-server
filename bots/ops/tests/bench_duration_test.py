from mtg_ops.bench_scripts import BENCH, actor_expected_seconds

# Room left under the Run Command limit for a host slower than the one measured.
MARGIN = 0.9


def test_the_actor_bench_ends_with_a_margin_under_its_run_command_limit() -> None:
    assert actor_expected_seconds() <= MARGIN * BENCH.actor_timeout_seconds


def test_the_expected_actor_duration_counts_every_cell() -> None:
    assert actor_expected_seconds() > BENCH.env_cells * BENCH.env_seconds_per_cell
