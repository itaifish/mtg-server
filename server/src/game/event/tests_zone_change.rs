use super::{trigger_matches, GameEvent, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::ability::TriggeredAbility;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::state::tests_helper::two_player_game;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const SOURCE: u64 = 1;
const TOKEN: u64 = 2;

fn trigger(trigger: TriggerEvent, filters: Vec<TriggerFilter>) -> TriggeredAbility {
    TriggeredAbility {
        trigger,
        filters,
        effect: Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: "test trigger".into(),
    }
}

fn token_created_by(controller: &str) -> GameEvent {
    GameEvent::ZoneChange {
        object_id: TOKEN,
        from: None,
        to: ZoneType::Battlefield,
        owner: controller.into(),
        controller: controller.into(),
    }
}

fn matches(ability: &TriggeredAbility, event: &GameEvent) -> bool {
    trigger_matches(ability, event, SOURCE, ALICE, &two_player_game())
}

#[test]
fn object_from_no_zone_matches_an_enters_trigger() {
    let ability = trigger(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![],
    );

    assert!(matches(&ability, &token_created_by(ALICE)));
}

#[test]
fn object_from_no_zone_matches_no_leaves_trigger() {
    for zone in [ZoneType::Library, ZoneType::None] {
        let ability = trigger(TriggerEvent::LeavesZone { zone }, vec![]);

        assert!(!matches(&ability, &token_created_by(ALICE)), "{zone:?}");
    }
}

#[test]
fn object_from_no_zone_matches_no_zone_transition_trigger() {
    let ability = trigger(
        TriggerEvent::ZoneTransition {
            from: ZoneType::Library,
            to: ZoneType::Battlefield,
        },
        vec![],
    );

    assert!(!matches(&ability, &token_created_by(ALICE)));
}

#[test]
fn controlled_by_filter_reads_the_controller_of_the_zone_change() {
    let yours = trigger(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::ControlledBy(TriggerPlayerRef::You)],
    );
    let opponents = trigger(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::ControlledBy(TriggerPlayerRef::Opponent)],
    );

    assert!(matches(&yours, &token_created_by(ALICE)));
    assert!(!matches(&yours, &token_created_by(BOB)));
    assert!(matches(&opponents, &token_created_by(BOB)));
    assert!(!matches(&opponents, &token_created_by(ALICE)));
}

#[test]
fn opponent_filter_does_not_match_an_event_that_has_no_player() {
    let ability = trigger(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::Opponent)],
    );

    assert!(!matches(&ability, &token_created_by(BOB)));
}
