use super::card_by_name;
use super::tests_affinity_support::{choose, is_on_battlefield, paid, resolve_all};
use super::tests_support::{
    add_mana, answer, game, graveyard, hand, in_hand, in_library, life, permanent, power_toughness,
    resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, activate_mana_ability, play_land};
use crate::engine::state_based;
use crate::game::card::CardType;
use crate::game::effect::LibraryFilter;
use crate::game::mana::ManaType;
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::{lore_counter, DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const FIRST_ABILITY: usize = 0;
const REEF_COLORLESS: usize = 0;
const REEF_BLUE: usize = 1;
const ISLET_BLUE: usize = 0;
const ISLET_DRAW: usize = 2;
const SAGA_MANA: usize = 0;
const SAGA_CONSTRUCT: usize = 1;

fn pool(state: &GameState, mana: ManaType) -> u32 {
    state.get_player(ALICE).unwrap().mana_pool.available(mana)
}

#[test]
fn steam_vents_enters_untapped_for_two_life() {
    let mut state = game();
    let vents = in_hand(&mut state, ALICE, "Steam Vents");
    let before = life(&state, ALICE);

    play_land(&mut state, ALICE, vents).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(!state.objects[&vents].tapped);
    assert_eq!(life(&state, ALICE), before - 2);
}

#[test]
fn spirebluff_canal_enters_tapped_with_three_other_lands() {
    let mut state = game();
    let early = in_hand(&mut state, ALICE, "Spirebluff Canal");
    permanent(&mut state, ALICE, "Island");
    permanent(&mut state, ALICE, "Island");
    play_land(&mut state, ALICE, early).unwrap();
    assert!(!state.objects[&early].tapped);

    state.lands_played_this_turn = 0;
    let late = in_hand(&mut state, ALICE, "Spirebluff Canal");
    play_land(&mut state, ALICE, late).unwrap();
    assert!(state.objects[&late].tapped);
}

#[test]
fn fiery_islet_taps_for_blue_for_a_life_and_cycles_itself() {
    let mut state = game();
    let islet = permanent(&mut state, ALICE, "Fiery Islet");
    let before = life(&state, ALICE);
    activate_mana_ability(&mut state, ALICE, islet, ISLET_BLUE).unwrap();
    assert_eq!(pool(&state, ManaType::Blue), 1);
    assert_eq!(life(&state, ALICE), before - 1);

    state.objects.get_mut(&islet).unwrap().tapped = false;
    in_library(&mut state, ALICE, &["Island"]);
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    activate_ability(
        &mut state,
        ALICE,
        islet,
        ISLET_DRAW,
        vec![],
        &[paid(ManaType::Colorless, 1)],
    )
    .unwrap();
    resolve(&mut state);
    assert!(graveyard(&state, ALICE).contains(&islet));
    assert_eq!(hand(&state, ALICE).len(), 1);
}

// CR 605.3b: the damage comes with the mana, without the stack.
#[test]
fn shivan_reef_deals_one_damage_for_colored_mana_only() {
    let mut state = game();
    let reef = permanent(&mut state, ALICE, "Shivan Reef");
    let before = life(&state, ALICE);

    activate_mana_ability(&mut state, ALICE, reef, REEF_COLORLESS).unwrap();
    assert_eq!(life(&state, ALICE), before);

    state.objects.get_mut(&reef).unwrap().tapped = false;
    activate_mana_ability(&mut state, ALICE, reef, REEF_BLUE).unwrap();
    assert_eq!(life(&state, ALICE), before - 1);
    assert_eq!(pool(&state, ManaType::Blue), 1);
    assert!(state.stack.is_empty());
}

// CR 712.12: the back face of the modal double-faced card is played as a
// land.
#[test]
fn sink_into_stupor_can_be_played_as_soporific_springs() {
    let mut state = game();
    let card = in_hand(&mut state, ALICE, "Sink into Stupor");
    let before = life(&state, ALICE);

    play_land(&mut state, ALICE, card).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));

    assert!(is_on_battlefield(&state, card));
    assert_eq!(state.objects[&card].definition.name, "Soporific Springs");
    assert!(state.objects[&card].tapped);
    assert_eq!(life(&state, ALICE), before);
    assert_eq!(state.mana_value(card), 0);
    assert_eq!(state.lands_played_this_turn, 1);
}

#[test]
fn soporific_springs_returns_to_its_front_face_when_it_leaves() {
    let mut state = game();
    let card = in_hand(&mut state, ALICE, "Sink into Stupor");
    play_land(&mut state, ALICE, card).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    activate_mana_ability(&mut state, ALICE, card, FIRST_ABILITY).unwrap();
    assert_eq!(pool(&state, ManaType::Blue), 1);

    state.move_object(card, ZoneType::Hand);

    assert_eq!(state.objects[&card].definition.name, "Sink into Stupor");
}

// CR 714.2b, 714.3: chapter I as it enters, then one chapter in each
// precombat main phase, then the Saga is sacrificed (CR 714.4).
#[test]
fn urzas_saga_runs_its_three_chapters_and_is_sacrificed() {
    let mut state = game();
    let saga = in_hand(&mut state, ALICE, "Urza's Saga");
    let target = in_library(&mut state, ALICE, &["Mox Opal", "Engineered Explosives"])[0];

    play_land(&mut state, ALICE, saga).unwrap();
    resolve_all(&mut state);
    assert_eq!(state.objects[&saga].counter_count(&lore_counter()), 1);
    activate_mana_ability(&mut state, ALICE, saga, SAGA_MANA).unwrap();
    assert_eq!(pool(&state, ManaType::Colorless), 1);

    state.objects.get_mut(&saga).unwrap().tapped = false;
    state.phase = Phase::Beginning(BeginningStep::Draw);
    resolve(&mut state);
    resolve_all(&mut state);
    assert_eq!(state.objects[&saga].counter_count(&lore_counter()), 2);
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);
    activate_ability(
        &mut state,
        ALICE,
        saga,
        SAGA_CONSTRUCT,
        vec![],
        &[paid(ManaType::Colorless, 2)],
    )
    .unwrap();
    resolve(&mut state);
    let construct = tokens_named(&state, "Construct")[0];
    assert_eq!(power_toughness(&state, construct), (1, 1));

    state.phase = Phase::Beginning(BeginningStep::Draw);
    resolve(&mut state);
    resolve(&mut state);
    choose(&mut state, ALICE, "Mox Opal");
    resolve_all(&mut state);
    state_based::check(&mut state);

    assert!(is_on_battlefield(&state, target));
    assert!(graveyard(&state, ALICE).contains(&saga));
}

#[test]
fn urzas_saga_cannot_find_a_card_with_x_in_its_cost() {
    let explosives = card_by_name("Engineered Explosives").unwrap();
    let mox = card_by_name("Mox Opal").unwrap();
    let shadowspear = card_by_name("Shadowspear").unwrap();
    let filter = LibraryFilter {
        card_types: vec![CardType::Artifact],
        mana_cost_in: vec![
            ManaCost { symbols: vec![] },
            ManaCost {
                symbols: vec![ManaSymbol::Generic(1)],
            },
        ],
        ..Default::default()
    };
    assert!(!filter.matches(explosives));
    assert!(filter.matches(mox));
    assert!(filter.matches(shadowspear));
}

// CR 714.3b, 714.4: under Blood Moon the Saga is a Mountain with no chapter
// abilities. It gets no more lore counters and is not sacrificed.
#[test]
fn urzas_saga_under_blood_moon_stays_as_a_mountain() {
    let mut state = game();
    permanent(&mut state, BOB, "Blood Moon");
    let saga = in_hand(&mut state, ALICE, "Urza's Saga");

    play_land(&mut state, ALICE, saga).unwrap();
    resolve_all(&mut state);
    state.add_precombat_lore_counters();
    state_based::check(&mut state);

    assert!(is_on_battlefield(&state, saga));
    assert_eq!(state.objects[&saga].counter_count(&lore_counter()), 1);
    activate_mana_ability(&mut state, ALICE, saga, FIRST_ABILITY).unwrap();
    assert_eq!(pool(&state, ManaType::Red), 1);
}
