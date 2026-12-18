use serde_json::{json, Value as Json};

use super::{AlternativeCost, CastZone};
use crate::game::mana::ManaCost;
use crate::game::zone::ZoneType;

const FROM_ZONE: &str = "from_zone";
const ANY_CAST_ZONE: &str = "any_cast_zone";

fn no_mana() -> ManaCost {
    ManaCost { symbols: vec![] }
}

fn stored(cost: &AlternativeCost) -> Json {
    serde_json::to_value(cost).unwrap()
}

#[test]
fn spectacle_evoke_dash_impending_and_pitch_name_no_zone() {
    let costs = [
        AlternativeCost::spectacle(no_mana()),
        AlternativeCost::evoke(no_mana()),
        AlternativeCost::dash(no_mana()),
        AlternativeCost::impending(no_mana()),
        AlternativeCost::pitch(vec![]),
        AlternativeCost::sacrifice(0, vec![]),
    ];

    assert!(costs.iter().all(|cost| cost.cast_from == CastZone::Any));
}

#[test]
fn warp_is_cast_from_the_hand() {
    let cost = AlternativeCost::warp(no_mana());

    assert_eq!(cost.cast_from, CastZone::Only(ZoneType::Hand));
}

#[test]
fn a_cost_for_any_zone_is_stored_with_the_hand_for_older_builds() {
    let json = stored(&AlternativeCost::spectacle(no_mana()));

    assert_eq!(json[FROM_ZONE], json!("Hand"));
    assert_eq!(json[ANY_CAST_ZONE], json!(true));
}

#[test]
fn a_cost_for_one_zone_is_stored_as_before() {
    let json = stored(&AlternativeCost::escape(no_mana(), 1));

    assert_eq!(json[FROM_ZONE], json!("Graveyard"));
    assert!(json.get(ANY_CAST_ZONE).is_none());
}

#[test]
fn a_cost_stored_by_an_older_build_keeps_its_zone() {
    let mut json = stored(&AlternativeCost::spectacle(no_mana()));
    json.as_object_mut().unwrap().remove(ANY_CAST_ZONE);

    let cost: AlternativeCost = serde_json::from_value(json).unwrap();

    assert_eq!(cost.cast_from, CastZone::Only(ZoneType::Hand));
}

#[test]
fn a_cost_for_any_zone_reads_back_the_same() {
    let cost: AlternativeCost =
        serde_json::from_value(stored(&AlternativeCost::evoke(no_mana()))).unwrap();

    assert_eq!(cost.cast_from, CastZone::Any);
}
