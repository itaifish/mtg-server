use crate::game::card::ObjectId;
use crate::game::event::TriggerEvent;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::player::STARTING_LIFE_TOTAL;
use crate::game::state::tests_helper::{add_creature, add_watcher, triggers_from, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, BlockerInfo, CombatState, GameState};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const ATTACKER_POWER: i32 = 4;
const BLOCKER_SIZE: i32 = 2;

fn blocked_by_two(state: &mut GameState) -> (ObjectId, ObjectId, ObjectId) {
    let attacker = add_creature(state, ALICE, ATTACKER_POWER, ATTACKER_POWER);
    let first = add_creature(state, BOB, BLOCKER_SIZE, BLOCKER_SIZE);
    let second = add_creature(state, BOB, BLOCKER_SIZE, BLOCKER_SIZE);
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.combat = Some(CombatState {
        attackers: vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(BOB.into()),
        }],
        blockers: [first, second]
            .into_iter()
            .map(|object_id| BlockerInfo {
                object_id,
                blocking: attacker,
                removed: false,
            })
            .collect(),
        blockers_declared: true,
        ..Default::default()
    });
    (attacker, first, second)
}

// CR 120.3f, 702.15b
#[test]
fn lifelink_damage_divided_among_blockers_is_one_life_gain_event() {
    let mut state = two_player_game();
    let (attacker, first, second) = blocked_by_two(&mut state);
    state
        .objects
        .get_mut(&attacker)
        .unwrap()
        .keywords
        .insert(Keyword::Lifelink, 1);
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::LifeGained, vec![]);
    let mut division = vec![SpellTarget::Object(first); BLOCKER_SIZE as usize];
    division.extend(vec![SpellTarget::Object(second); BLOCKER_SIZE as usize]);
    state.divide_combat_damage(attacker, division).unwrap();

    state.deal_combat_damage();

    assert_eq!(
        state.get_player(ALICE).unwrap().life_total,
        STARTING_LIFE_TOTAL + ATTACKER_POWER
    );
    assert_eq!(triggers_from(&state, watcher), 1);
}
