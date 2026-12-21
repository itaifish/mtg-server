from pathlib import Path

from mtg_ops.stack import FLEETS, INSTANCE_TYPES

PRICES = (
    Path(__file__).resolve().parents[3]
    / "infra"
    / "lib"
    / "bots"
    / "lambda"
    / "spend-accumulator.ts"
)


def test_on_demand_prices_match_the_spend_meter() -> None:
    text = PRICES.read_text()
    for instance_type, spec in INSTANCE_TYPES.items():
        assert f"'{instance_type}': {spec.on_demand_price}," in text, instance_type


def test_every_fleet_type_has_a_spec() -> None:
    for spec in FLEETS.values():
        assert set(spec.instance_types) <= set(INSTANCE_TYPES)
