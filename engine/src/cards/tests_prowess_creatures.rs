use super::tests_affinity_support::{choose, is_on_battlefield, paid, resolve_all};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, graveyard, in_graveyard, in_hand, in_library, object,
    permanent, player, power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::engine::actions::combat::{declare_attackers, MUST_ATTACK};
use crate::engine::actions::legality::NOT_SORCERY_SPEED;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, GameState};

const PLOT: usize = 0;
const DELIRIUM_CARDS: [&str; 4] = ["Lightning Bolt", "Preordain", "Mishra's Bauble", "Mountain"];

fn cast_bolt_at_bob(state: &mut GameState) -> ObjectId {
    let bolt = in_hand(state, ALICE, "Lightning Bolt");
    add_mana(state, ALICE, ManaType::Red, 1);
    cast(state, ALICE, bolt, vec![player(BOB)]).unwrap();
    bolt
}

fn turn_on_delirium(state: &mut GameState) {
    for name in DELIRIUM_CARDS {
        in_graveyard(state, ALICE, name);
    }
}

fn plot_payment() -> [SymbolPayment; 2] {
    [paid(ManaType::Red, 1), paid(ManaType::Red, 1)]
}

fn attacks_bob(object_id: ObjectId) -> AttackerInfo {
    AttackerInfo {
        object_id,
        target: AttackTarget::Player(BOB.into()),
    }
}

// CR 702.108a
#[test]
fn monastery_swiftspear_gets_plus_one_plus_one_when_its_controller_casts_a_noncreature_spell() {
    let mut state = game();
    let swiftspear = permanent(&mut state, ALICE, "Monastery Swiftspear");

    cast_bolt_at_bob(&mut state);
    resolve(&mut state);

    assert_eq!(power_toughness(&state, swiftspear), (2, 3));
}

#[test]
fn monastery_swiftspear_does_not_grow_for_a_creature_spell() {
    let mut state = game();
    let swiftspear = permanent(&mut state, ALICE, "Monastery Swiftspear");
    let piker = in_hand(&mut state, ALICE, "Goblin Piker");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, piker, vec![]).unwrap();
    resolve_all(&mut state);

    assert!(is_on_battlefield(&state, piker));
    assert_eq!(power_toughness(&state, swiftspear), (1, 2));
}

#[test]
fn monastery_swiftspear_does_not_grow_for_a_spell_an_opponent_casts() {
    let mut state = game();
    let swiftspear = permanent(&mut state, BOB, "Monastery Swiftspear");

    cast_bolt_at_bob(&mut state);
    resolve_all(&mut state);

    assert_eq!(power_toughness(&state, swiftspear), (1, 2));
}

// CR 702.10b
#[test]
fn monastery_swiftspear_attacks_the_turn_it_is_cast() {
    let mut state = game();
    let swiftspear = in_hand(&mut state, ALICE, "Monastery Swiftspear");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, swiftspear, vec![]).unwrap();
    resolve_all(&mut state);

    attack_bob(&mut state, &[swiftspear]);

    assert!(state.objects[&swiftspear].tapped);
}

// CR 701.25a
#[test]
fn dragons_rage_channeler_surveils_when_its_controller_casts_a_noncreature_spell() {
    let mut state = game();
    permanent(&mut state, ALICE, "Dragon's Rage Channeler");
    let top = in_library(&mut state, ALICE, &["Mountain"])[0];

    cast_bolt_at_bob(&mut state);
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(graveyard(&state, ALICE).contains(&top));
}

#[test]
fn dragons_rage_channeler_is_a_one_one_without_delirium() {
    let mut state = game();
    let channeler = permanent(&mut state, ALICE, "Dragon's Rage Channeler");
    in_graveyard(&mut state, ALICE, "Lightning Bolt");

    assert_eq!(power_toughness(&state, channeler), (1, 1));
    assert!(!state.has_effective_keyword(channeler, &Keyword::Flying));
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    declare_attackers(&mut state, ALICE, vec![]).unwrap();
}

#[test]
fn dragons_rage_channeler_with_delirium_is_a_three_three_flier() {
    let mut state = game();
    let channeler = permanent(&mut state, ALICE, "Dragon's Rage Channeler");
    turn_on_delirium(&mut state);

    assert_eq!(power_toughness(&state, channeler), (3, 3));
    assert!(state.has_effective_keyword(channeler, &Keyword::Flying));
}

// CR 508.1d
#[test]
fn dragons_rage_channeler_with_delirium_must_attack() {
    let mut state = game();
    let channeler = permanent(&mut state, ALICE, "Dragon's Rage Channeler");
    turn_on_delirium(&mut state);
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);

    assert_illegal(declare_attackers(&mut state, ALICE, vec![]), MUST_ATTACK);
    declare_attackers(&mut state, ALICE, vec![attacks_bob(channeler)]).unwrap();
}

// CR 508.1d: a tapped creature is not able to attack.
#[test]
fn a_tapped_dragons_rage_channeler_with_delirium_stays_home() {
    let mut state = game();
    let channeler = permanent(&mut state, ALICE, "Dragon's Rage Channeler");
    turn_on_delirium(&mut state);
    state.objects.get_mut(&channeler).unwrap().tapped = true;
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);

    declare_attackers(&mut state, ALICE, vec![]).unwrap();
}

#[test]
fn slickshot_show_off_gets_plus_two_power_when_its_controller_casts_a_noncreature_spell() {
    let mut state = game();
    let show_off = permanent(&mut state, ALICE, "Slickshot Show-Off");

    cast_bolt_at_bob(&mut state);
    resolve(&mut state);

    assert_eq!(power_toughness(&state, show_off), (3, 2));
    assert!(state.has_effective_keyword(show_off, &Keyword::Flying));
    assert!(state.has_effective_keyword(show_off, &Keyword::Haste));
}

// CR 702.170a, 116.2k: plot exiles the card without the stack.
#[test]
fn slickshot_show_off_is_plotted_from_the_hand_as_a_special_action() {
    let mut state = game();
    let show_off = in_hand(&mut state, ALICE, "Slickshot Show-Off");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    activate_ability(&mut state, ALICE, show_off, PLOT, vec![], &plot_payment()).unwrap();

    assert!(state.exile.contains(&show_off));
    assert!(state.is_plotted(show_off));
    assert!(state.stack.is_empty());
    assert!(state.has_priority(ALICE));
}

// CR 702.170b: plot is a special action, not an activated ability.
#[test]
fn pithing_needle_does_not_stop_plot() {
    let mut state = game();
    let needle = in_hand(&mut state, ALICE, "Pithing Needle");
    let show_off = in_hand(&mut state, ALICE, "Slickshot Show-Off");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    cast(&mut state, ALICE, needle, vec![]).unwrap();
    resolve(&mut state);
    choose(&mut state, ALICE, "Slickshot Show-Off");
    assert!(is_on_battlefield(&state, needle));

    add_mana(&mut state, ALICE, ManaType::Red, 2);
    activate_ability(&mut state, ALICE, show_off, PLOT, vec![], &plot_payment()).unwrap();

    assert!(state.exile.contains(&show_off));
    assert!(state.is_plotted(show_off));
}

// CR 702.170d: the plotted card is cast on a later turn.
#[test]
fn a_plotted_slickshot_show_off_cannot_be_cast_the_turn_it_was_plotted() {
    let mut state = game();
    let show_off = in_hand(&mut state, ALICE, "Slickshot Show-Off");
    add_mana(&mut state, ALICE, ManaType::Red, 4);
    activate_ability(&mut state, ALICE, show_off, PLOT, vec![], &plot_payment()).unwrap();

    assert!(cast(&mut state, ALICE, show_off, vec![]).is_err());
}

// CR 702.170d: no mana is paid for the plotted card.
#[test]
fn a_plotted_slickshot_show_off_is_cast_for_free_on_a_later_turn() {
    let mut state = game();
    let show_off = in_hand(&mut state, ALICE, "Slickshot Show-Off");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    activate_ability(&mut state, ALICE, show_off, PLOT, vec![], &plot_payment()).unwrap();
    state.turn_number += 1;

    let listed = for_player(&state, ALICE).iter().any(|action| {
        matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == show_off)
    });
    cast(&mut state, ALICE, show_off, vec![]).unwrap();
    resolve_all(&mut state);

    assert!(listed);
    assert!(is_on_battlefield(&state, show_off));
}

// CR 702.170d: the plotted card is cast as a sorcery.
#[test]
fn a_plotted_slickshot_show_off_is_not_cast_during_combat() {
    let mut state = game();
    let show_off = in_hand(&mut state, ALICE, "Slickshot Show-Off");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    activate_ability(&mut state, ALICE, show_off, PLOT, vec![], &plot_payment()).unwrap();
    state.turn_number += 1;
    state.phase = Phase::Combat(CombatStep::BeginningOfCombat);

    assert_illegal(cast(&mut state, ALICE, show_off, vec![]), NOT_SORCERY_SPEED);
}

// CR 702.170a: plot only while the stack is empty.
#[test]
fn slickshot_show_off_is_not_plotted_while_a_spell_is_on_the_stack() {
    let mut state = game();
    let show_off = in_hand(&mut state, ALICE, "Slickshot Show-Off");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    cast_bolt_at_bob(&mut state);

    let plotted = activate_ability(&mut state, ALICE, show_off, PLOT, vec![], &plot_payment());

    assert_illegal(plotted, NOT_SORCERY_SPEED);
    assert!(state.is_in_hand(ALICE, show_off));
}

#[test]
fn a_plotted_card_of_an_opponent_cannot_be_cast() {
    let mut state = game();
    let show_off = in_hand(&mut state, ALICE, "Slickshot Show-Off");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    activate_ability(&mut state, ALICE, show_off, PLOT, vec![], &plot_payment()).unwrap();
    state.turn_number += 1;

    assert!(!state.may_cast_from_exile(BOB, show_off));
    assert!(state.may_cast_from_exile(ALICE, show_off));
    assert_eq!(object(show_off), object(show_off));
}
