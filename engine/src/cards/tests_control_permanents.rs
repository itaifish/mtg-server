use super::all_card_names;
use super::tests_affinity_support::{choose, is_on_battlefield, paid};
use super::tests_control_support::choose_objects;
use super::tests_rakdos_support::answer_first;
use super::tests_support::{
    add_mana, answer, cast, definition, game, graveyard, hand, in_hand, life, object, permanent,
    player, resolve, ALICE, BOB,
};
use crate::engine::actions::etb::MAX_CHOSEN_NUMBER;
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::ability::IMPRINT_COUNTER_PREFIX;
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const STARTING_LIFE: i32 = 20;
const EVOKE: CastWay = CastWay::Alternative(0);
const SCEPTER_COPY: usize = 0;
const KICKER: [u32; 1] = [0];
const BOB_INDEX: usize = 1;
const ALICE_INDEX: usize = 0;
const PRELATE_NUMBER: u32 = 1;

fn cast_evoked(state: &mut GameState, solitude: ObjectId) -> Result<(), String> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: solitude,
            targets: Some(vec![]),
            way: Some(EVOKE),
            ..Default::default()
        },
    )
    .map_err(|error| error.to_string())
}

/// Answers the decisions that follow a resolution: `target` for the choice
/// of Solitude's target, and the first option for every other choice.
fn settle_with_target(state: &mut GameState, target: Option<ObjectId>) {
    loop {
        let Some(decision) = &state.pending_decision else {
            if state.stack.is_empty() {
                return;
            }
            resolve(state);
            continue;
        };
        let player_id = decision.player_id.clone();
        match &decision.kind {
            DecisionKind::ChooseObjects { .. } => {
                let chosen: Vec<ObjectId> = target.into_iter().collect();
                choose_objects(state, &player_id, &chosen);
            }
            _ => answer_first(state),
        }
    }
}

#[test]
fn solitude_has_flash_and_lifelink() {
    let mut state = game();
    let solitude = in_hand(&mut state, ALICE, "Solitude");
    state.active_player_index = BOB_INDEX;
    state.priority_index = ALICE_INDEX;
    add_mana(&mut state, ALICE, ManaType::White, 5);

    cast(&mut state, ALICE, solitude, vec![]).unwrap();
    settle_with_target(&mut state, None);

    assert!(is_on_battlefield(&state, solitude));
    let card = state.effective_card(solitude).unwrap();
    assert!(card.has_keyword(&Keyword::Lifelink));
    assert!(card.has_keyword(&Keyword::Flash));
}

// CR 608.2h: the life is the power the creature had on the battlefield.
#[test]
fn solitude_exiles_another_creature_and_its_controller_gains_life_equal_to_its_power() {
    let mut state = game();
    let solitude = in_hand(&mut state, ALICE, "Solitude");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::White, 5);

    cast(&mut state, ALICE, solitude, vec![]).unwrap();
    resolve(&mut state);
    let DecisionKind::ChooseObjects { legal, min, .. } =
        &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the choice of a target");
    };
    assert_eq!(
        legal,
        &vec![object(bears)],
        "Solitude is not another creature"
    );
    assert_eq!(*min, 0, "up to one target");
    settle_with_target(&mut state, Some(bears));

    assert!(state.exile.contains(&bears));
    assert_eq!(life(&state, BOB), STARTING_LIFE + 2);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert!(is_on_battlefield(&state, solitude));
}

// CR 702.74a: the evoked creature is sacrificed when it enters, and its
// enters ability still resolves.
#[test]
fn solitude_evoked_by_exiling_a_white_card_exiles_a_creature_and_is_sacrificed() {
    let mut state = game();
    let solitude = in_hand(&mut state, ALICE, "Solitude");
    let silence = in_hand(&mut state, ALICE, "Silence");
    let preordain = in_hand(&mut state, ALICE, "Preordain");
    let guide = permanent(&mut state, BOB, "Guide of Souls");

    cast_evoked(&mut state, solitude).unwrap();
    let DecisionKind::ChooseObjects { legal, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the choice of a card to exile");
    };
    assert_eq!(legal, &vec![object(silence)], "a blue card does not pay");
    choose_objects(&mut state, ALICE, &[silence]);
    assert!(state.exile.contains(&silence));
    settle_with_target(&mut state, Some(guide));

    assert!(state.exile.contains(&guide));
    assert_eq!(graveyard(&state, ALICE), vec![solitude]);
    assert_eq!(hand(&state, ALICE), vec![preordain]);
    assert_eq!(life(&state, BOB), STARTING_LIFE + 1);
}

#[test]
fn solitude_cannot_be_evoked_without_another_white_card_in_hand() {
    let mut state = game();
    let solitude = in_hand(&mut state, ALICE, "Solitude");
    in_hand(&mut state, ALICE, "Preordain");

    assert!(cast_evoked(&mut state, solitude).is_err());
    assert_eq!(hand(&state, ALICE).len(), 2);
}

fn imprinted(state: &GameState, scepter: ObjectId) -> Vec<String> {
    state.objects[&scepter]
        .counters
        .iter()
        .filter_map(|entry| match &entry.counter_type {
            CounterType::Named(name) => name.strip_prefix(IMPRINT_COUNTER_PREFIX),
            _ => None,
        })
        .map(str::to_string)
        .collect()
}

/// Alice casts Isochron Scepter and exiles `card` with it.
fn scepter_with(state: &mut GameState, card: &str) -> (ObjectId, ObjectId) {
    let scepter = in_hand(state, ALICE, "Isochron Scepter");
    let imprint = in_hand(state, ALICE, card);
    add_mana(state, ALICE, ManaType::Colorless, 2);
    cast(state, ALICE, scepter, vec![]).unwrap();
    resolve(state);
    resolve(state);
    answer(state, ALICE, DecisionAnswer::YesNo(true));
    choose(state, ALICE, card);
    assert_eq!(imprinted(state, scepter), vec![imprint.to_string()]);
    assert!(state.exile.contains(&imprint));
    (scepter, imprint)
}

fn activate_scepter(state: &mut GameState, scepter: ObjectId) {
    add_mana(state, ALICE, ManaType::Colorless, 2);
    let payment = [paid(ManaType::Colorless, 2)];
    activate_ability(state, ALICE, scepter, SCEPTER_COPY, vec![], &payment).unwrap();
    resolve(state);
}

#[test]
fn isochron_scepter_imprints_only_an_instant_with_mana_value_two_or_less() {
    let mut state = game();
    let scepter = in_hand(&mut state, ALICE, "Isochron Scepter");
    in_hand(&mut state, ALICE, "Mystical Dispute");
    in_hand(&mut state, ALICE, "Preordain");
    in_hand(&mut state, ALICE, "Silence");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    cast(&mut state, ALICE, scepter, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    let DecisionKind::ChooseMode { options, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the choice of a card to imprint");
    };
    assert_eq!(options, &vec!["Silence".to_string()]);
}

// CR 707.12: the copy is cast from exile while the ability resolves, and
// the exiled card stays in exile.
#[test]
fn isochron_scepter_casts_a_copy_of_the_exiled_card_without_paying_its_cost() {
    let mut state = game();
    let (scepter, chant) = scepter_with(&mut state, "Orim's Chant");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    let objects_before = state.objects.len();

    activate_scepter(&mut state, scepter);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );
    assert!(state.pending_decision.is_none(), "no kicker without mana");
    assert_eq!(state.stack.len(), 1, "the copy is a spell on the stack");
    assert_eq!(state.spells_cast_this_turn(ALICE), 2, "the copy was cast");
    resolve(&mut state);

    assert!(cast(&mut state, BOB, bolt, vec![player(ALICE)]).is_err());
    assert!(state.exile.contains(&chant));
    assert_eq!(state.exile.len(), 1, "the copy ceased to exist");
    assert_eq!(state.objects.len(), objects_before);
    assert!(state.objects[&scepter].tapped);
    assert!(!state.creatures_cant_attack());
}

// CR 601.2b: a spell cast without paying its mana cost can still be kicked
// with mana from the pool.
#[test]
fn isochron_scepter_copy_of_orims_chant_can_be_kicked() {
    let mut state = game();
    let (scepter, _) = scepter_with(&mut state, "Orim's Chant");

    activate_scepter(&mut state, scepter);
    add_mana(&mut state, ALICE, ManaType::White, 1);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );
    answer(&mut state, ALICE, DecisionAnswer::Modes(KICKER.to_vec()));
    resolve(&mut state);

    assert!(state.creatures_cant_attack());
}

#[test]
fn isochron_scepter_copy_of_orims_chant_need_not_be_kicked() {
    let mut state = game();
    let (scepter, _) = scepter_with(&mut state, "Orim's Chant");

    activate_scepter(&mut state, scepter);
    add_mana(&mut state, ALICE, ManaType::White, 1);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![]));
    resolve(&mut state);

    assert!(!state.creatures_cant_attack());
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::White), 1);
}

#[test]
fn isochron_scepter_copy_is_optional() {
    let mut state = game();
    let (scepter, silence) = scepter_with(&mut state, "Silence");

    activate_scepter(&mut state, scepter);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));

    assert!(state.stack.is_empty());
    assert_eq!(
        state.exile.iter().copied().collect::<Vec<_>>(),
        vec![silence]
    );
    assert_eq!(state.spells_cast_this_turn(ALICE), 1);
}

#[test]
fn isochron_scepter_with_no_exiled_card_does_nothing() {
    let mut state = game();
    let scepter = permanent(&mut state, ALICE, "Isochron Scepter");

    activate_scepter(&mut state, scepter);

    assert!(state.pending_decision.is_none());
    assert!(state.stack.is_empty());
}

// CR 307.5: under an opponent's Teferi a spell can't be cast while an
// ability resolves.
#[test]
fn isochron_scepter_offers_no_copy_under_an_opponents_teferi() {
    let mut state = game();
    let (scepter, _) = scepter_with(&mut state, "Silence");
    permanent(&mut state, BOB, "Teferi, Time Raveler");

    activate_scepter(&mut state, scepter);

    assert!(state.pending_decision.is_none());
    assert!(state.stack.is_empty());
}

fn prelate_on(state: &mut GameState, number: u32) -> ObjectId {
    let prelate = in_hand(state, ALICE, "Sanctum Prelate");
    add_mana(state, ALICE, ManaType::White, 3);
    cast(state, ALICE, prelate, vec![]).unwrap();
    resolve(state);
    let kind = &state.pending_decision.as_ref().unwrap().kind;
    assert!(matches!(kind, DecisionKind::ChooseNumber { min: 0, .. }));
    answer(state, ALICE, DecisionAnswer::Number(number));
    assert!(is_on_battlefield(state, prelate));
    prelate
}

#[test]
fn sanctum_prelate_stops_noncreature_spells_with_the_chosen_mana_value() {
    let mut state = game();
    prelate_on(&mut state, PRELATE_NUMBER);
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let guide = in_hand(&mut state, BOB, "Guide of Souls");
    let silence = in_hand(&mut state, ALICE, "Silence");
    let erode = in_hand(&mut state, ALICE, "Razorgrass Ambush");
    add_mana(&mut state, ALICE, ManaType::White, 3);
    add_mana(&mut state, BOB, ManaType::Red, 1);
    add_mana(&mut state, BOB, ManaType::White, 1);

    assert!(
        cast(&mut state, ALICE, silence, vec![]).is_err(),
        "it stops its controller too"
    );
    assert!(
        cast(&mut state, ALICE, erode, vec![]).is_err(),
        "mana value two needs a target"
    );
    state.priority_index = BOB_INDEX;
    state.active_player_index = BOB_INDEX;
    assert!(cast(&mut state, BOB, bolt, vec![player(ALICE)]).is_err());
    cast(&mut state, BOB, guide, vec![]).unwrap();
    assert_eq!(hand(&state, BOB), vec![bolt]);
}

// CR 202.3e: X on the stack is the value chosen for it.
#[test]
fn sanctum_prelate_counts_the_x_of_a_spell() {
    let mut state = game();
    prelate_on(&mut state, PRELATE_NUMBER);
    let ending = in_hand(&mut state, ALICE, "Prismatic Ending");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    let with_x = |x| CastRequest {
        object_id: ending,
        targets: Some(vec![object(guide)]),
        x: Some(x),
        ..Default::default()
    };

    assert!(cast_spell_with(&mut state, ALICE, with_x(0)).is_err());
    cast_spell_with(&mut state, ALICE, with_x(1)).unwrap();
}

// CR 608.2g: the copy is cast while the ability resolves, so its caster
// needs no priority and it can be cast on another player's turn.
#[test]
fn isochron_scepter_casts_its_copy_on_an_opponents_turn() {
    let mut state = game();
    let (scepter, _) = scepter_with(&mut state, "Silence");
    let guide = in_hand(&mut state, BOB, "Guide of Souls");
    add_mana(&mut state, BOB, ManaType::White, 1);
    state.active_player_index = BOB_INDEX;
    state.priority_index = ALICE_INDEX;

    activate_scepter(&mut state, scepter);
    assert_eq!(state.priority_player().id, BOB);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    assert_eq!(state.stack.len(), 1);
    resolve(&mut state);

    assert!(cast(&mut state, BOB, guide, vec![]).is_err());
    assert_eq!(state.exile.len(), 1);
}

// CR 707.12, 704.5e: a copy that can't be cast is not left in exile.
#[test]
fn isochron_scepter_copy_with_no_legal_target_is_not_made() {
    let mut state = game();
    let (scepter, erode) = scepter_with(&mut state, "Erode");

    activate_scepter(&mut state, scepter);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(state.exile.iter().copied().collect::<Vec<_>>(), vec![erode]);
}

#[test]
fn isochron_scepter_copy_of_erode_destroys_its_target() {
    let mut state = game();
    let (scepter, _) = scepter_with(&mut state, "Erode");
    let guide = permanent(&mut state, BOB, "Guide of Souls");

    activate_scepter(&mut state, scepter);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    choose_objects(&mut state, ALICE, &[guide]);
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&guide));
}

// The number choice of a permanent such as Sanctum Prelate stops at
// `MAX_CHOSEN_NUMBER`, so every registered card must be nameable.
#[test]
fn no_registered_card_has_a_mana_value_above_the_greatest_number_offered() {
    for name in all_card_names() {
        let card = definition(name);
        let faces = [Some(&card), card.back_face.as_deref()];
        for face in faces.into_iter().flatten() {
            let mana_value = face.mana_cost.as_ref().map_or(0, |cost| cost.mana_value());
            assert!(mana_value <= MAX_CHOSEN_NUMBER, "{}", face.name);
        }
    }
}
