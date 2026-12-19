use super::tests_blink_support::cast_way;
use super::tests_goryos_support::{
    on_battlefield, settle_choosing, stock_library, ATRAXA, EPHEMERATE, FROG, GORYOS, GORYOS_MANA,
    GRISELBRAND, ISLAND, PLAINS, RIDDLER, SOLITUDE, TEFERI, THOUGHTSEIZE,
};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, graveyard, hand, in_graveyard, in_hand, in_library,
    object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::combat::declare_blockers;
use crate::engine::actions::{activate_ability, pass_priority};
use crate::game::card::ObjectId;
use crate::game::casting::CastWay;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, EndingStep, Phase};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const NIHIL_SPELLBOMB: &str = "Nihil Spellbomb";
const HIGH_NOON: &str = "High Noon";
const SPELL_SNARE: &str = "Spell Snare";
const FROG_DISCARD_ABILITY: usize = 0;
const WARP: CastWay = CastWay::Alternative(0);
const WARP_MANA: u32 = 2;
const RIDDLER_GENERIC: u32 = 3;
const RIDDLER_BLUE: u32 = 2;
/// The revealed cards hold one card of each of these seven types.
const SEVEN_TYPES: [&str; 7] = [
    NIHIL_SPELLBOMB,
    FROG,
    HIGH_NOON,
    EPHEMERATE,
    ISLAND,
    TEFERI,
    THOUGHTSEIZE,
];
const REVEAL_FILLER: [&str; 3] = [PLAINS, SPELL_SNARE, SOLITUDE];
const STEP_GUARD: usize = 200;
const LEGEND_RULE_KEEPS: usize = 1;
const LEGEND_RULE_DISCARDS: usize = 1;

/// Passes priority, resolving what is cast, until `done`.
fn pass_until(state: &mut GameState, done: impl Fn(&GameState) -> bool) {
    for _ in 0..STEP_GUARD {
        if done(state) {
            return;
        }
        let waits_for_blockers = state.phase == Phase::Combat(CombatStep::DeclareBlockers)
            && state
                .combat
                .as_ref()
                .is_some_and(|combat| !combat.blockers_declared && !combat.attackers.is_empty());
        if waits_for_blockers {
            declare_blockers(state, BOB, vec![]).unwrap();
            continue;
        }
        let player_id = state.priority_player().id.clone();
        pass_priority(state, &player_id).unwrap();
    }
    panic!("the game never reached the state the test waits for");
}

fn choose_option(state: &mut GameState, label: &str) {
    let Some(DecisionKind::ChooseMode { options, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| &decision.kind)
    else {
        panic!("expected a choice of options");
    };
    let index = options
        .iter()
        .position(|option| option == label)
        .unwrap_or_else(|| panic!("{label} is not one of {options:?}"));
    answer(
        state,
        ALICE,
        DecisionAnswer::Modes(vec![u32::try_from(index).unwrap()]),
    );
}

fn atraxas_on_battlefield(state: &GameState) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|id| state.objects[id].definition.name == ATRAXA)
        .collect()
}

/// Psychic Frog's discard is a cost, so the discarded Griselbrand is in the
/// graveyard for Goryo's Vengeance before the ability resolves.
#[test]
fn psychic_frog_discards_griselbrand_for_goryos_vengeance() {
    let mut state = game();
    stock_library(&mut state, ALICE);
    let frog = permanent(&mut state, ALICE, FROG);
    let griselbrand = in_hand(&mut state, ALICE, GRISELBRAND);
    let goryos = in_hand(&mut state, ALICE, GORYOS);

    activate_ability(&mut state, ALICE, frog, FROG_DISCARD_ABILITY, vec![], &[]).unwrap();
    choose_option(&mut state, GRISELBRAND);
    assert!(graveyard(&state, ALICE).contains(&griselbrand));
    add_mana(&mut state, ALICE, ManaType::Black, GORYOS_MANA);
    cast(&mut state, ALICE, goryos, vec![object(griselbrand)]).unwrap();
    settle_choosing(&mut state, None);

    assert!(on_battlefield(&state, griselbrand));
}

#[test]
fn psychic_frog_draws_a_card_when_it_deals_combat_damage_to_a_player() {
    let mut state = game();
    let frog = permanent(&mut state, ALICE, FROG);
    let drawn = in_library(&mut state, ALICE, &[ISLAND])[0];
    in_library(&mut state, BOB, &[ISLAND]);

    attack_bob(&mut state, &[frog]);
    pass_until(&mut state, |state| {
        state.phase == Phase::PostcombatMain && state.stack.is_empty()
    });

    assert!(hand(&state, ALICE).contains(&drawn));
}

/// CR 704.5j: the legend rule keeps one of the two Atraxas.
#[test]
fn a_second_atraxa_from_goryos_vengeance_meets_the_legend_rule() {
    let mut state = game();
    stock_library(&mut state, ALICE);
    permanent(&mut state, ALICE, ATRAXA);
    let returned = in_graveyard(&mut state, ALICE, ATRAXA);
    let goryos = in_hand(&mut state, ALICE, GORYOS);
    add_mana(&mut state, ALICE, ManaType::Black, GORYOS_MANA);

    cast(&mut state, ALICE, goryos, vec![object(returned)]).unwrap();
    settle_choosing(&mut state, None);

    assert_eq!(atraxas_on_battlefield(&state).len(), LEGEND_RULE_KEEPS);
    assert_eq!(
        graveyard(&state, ALICE)
            .iter()
            .filter(|id| state.objects[id].definition.name == ATRAXA)
            .count(),
        LEGEND_RULE_DISCARDS
    );
}

/// The seven card types among the deck's 75 each give Atraxa a card.
#[test]
fn atraxa_keeps_an_artifact_and_an_enchantment_as_well_as_five_other_types() {
    let mut state = game();
    let revealed = [REVEAL_FILLER.as_slice(), SEVEN_TYPES.as_slice()].concat();
    in_library(&mut state, ALICE, &revealed);
    let atraxa = in_graveyard(&mut state, ALICE, ATRAXA);
    let goryos = in_hand(&mut state, ALICE, GORYOS);
    add_mana(&mut state, ALICE, ManaType::Black, GORYOS_MANA);

    cast(&mut state, ALICE, goryos, vec![object(atraxa)]).unwrap();
    settle_choosing(&mut state, None);

    assert_eq!(hand(&state, ALICE).len(), SEVEN_TYPES.len());
    assert_eq!(state.player_zones[ALICE].library.len(), REVEAL_FILLER.len());
}

/// CR 702.185a: a warped card is cast from exile on a later turn, for its
/// mana cost.
#[test]
fn a_warped_quantum_riddler_is_cast_from_exile_on_a_later_turn() {
    let mut state = game();
    stock_library(&mut state, ALICE);
    stock_library(&mut state, BOB);
    let riddler = in_hand(&mut state, ALICE, RIDDLER);
    add_mana(&mut state, ALICE, ManaType::Blue, WARP_MANA);
    cast_way(&mut state, ALICE, riddler, WARP, vec![]);
    settle_choosing(&mut state, None);

    pass_until(&mut state, |state| {
        state.phase == Phase::Ending(EndingStep::End) && state.stack.is_empty()
    });
    assert!(state.exile.contains(&riddler));

    pass_until(&mut state, |state| {
        state.active_player().id == ALICE && state.phase == Phase::PrecombatMain
    });
    add_mana(&mut state, ALICE, ManaType::Blue, RIDDLER_BLUE);
    add_mana(&mut state, ALICE, ManaType::Colorless, RIDDLER_GENERIC);
    cast(&mut state, ALICE, riddler, vec![]).unwrap();
    resolve(&mut state);
    settle_choosing(&mut state, None);

    assert!(on_battlefield(&state, riddler));
}
