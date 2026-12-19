use super::tests_affinity_support::{choose, paid};
use super::tests_ponza_support::{
    alice_has_priority, bobs_turn, is_on_battlefield, is_tapped, library, no, yes, zone_of,
};
use super::tests_support::{
    add_mana, cast, game, graveyard, in_hand, in_library, object, permanent, resolve, tokens_named,
    ALICE, BOB,
};
use super::tests_toolbox_support::pool;
use crate::engine::actions::legality::ACTIVATION_CONDITION_UNMET;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, activate_mana_ability, play_land};
use crate::game::ability::chosen_color_counter;
use crate::game::card::ObjectId;
use crate::game::mana::{Color, ManaType, SpendPurpose, SymbolPayment};
use crate::game::state::{DecisionKind, GameState};
use crate::game::zone::ZoneType;

const CASTLE: &str = "Castle Ardenvale";
const MONASTERY: &str = "Cori Mountain Monastery";
const CITADEL: &str = "Sunken Citadel";
const FIELD_OF_RUIN: &str = "Field of Ruin";
const DEMOLITION_FIELD: &str = "Demolition Field";
const SECOND_ABILITY: usize = 1;
/// The mana abilities of Sunken Citadel: one for each color in WUBRG
/// order, then the abilities that add two mana in the same order.
const CITADEL_WHITE: usize = 0;
const CITADEL_RED: usize = 3;
const CITADEL_TWO_RED: usize = 8;
const RED_OPTION: &str = "Red";
const LAND_ABILITY: SpendPurpose = SpendPurpose::Ability {
    of_colorless_eldrazi: false,
    of_land: true,
    creature_types: Vec::new(),
};

fn monastery_payment() -> [SymbolPayment; 2] {
    [paid(ManaType::Red, 3), paid(ManaType::Red, 1)]
}

fn land_mana(state: &GameState, player_id: &str, mana_type: ManaType) -> u32 {
    state
        .get_player(player_id)
        .unwrap()
        .mana_pool
        .available_for(mana_type, &LAND_ABILITY)
}

/// CR 514.2: the cleanup step ends the effects of the turn, then the next
/// player's turn starts.
fn end_turn(state: &mut GameState) {
    state.end_turn_effects();
    state.advance_turn();
}

fn play(state: &mut GameState, name: &str) -> ObjectId {
    let land = in_hand(state, ALICE, name);
    play_land(state, ALICE, land).unwrap();
    land
}

fn citadel_with_red(state: &mut GameState) -> ObjectId {
    let citadel = play(state, CITADEL);
    choose(state, ALICE, RED_OPTION);
    state.objects.get_mut(&citadel).unwrap().tapped = false;
    citadel
}

#[test]
fn castle_ardenvale_enters_tapped_without_a_plains() {
    let mut state = game();
    permanent(&mut state, ALICE, "Mountain");

    let castle = play(&mut state, CASTLE);

    assert!(is_tapped(&state, castle));
}

#[test]
fn castle_ardenvale_enters_untapped_beside_a_plains_and_adds_white() {
    let mut state = game();
    permanent(&mut state, ALICE, "Sacred Foundry");

    let castle = play(&mut state, CASTLE);
    assert!(!is_tapped(&state, castle));
    activate_mana_ability(&mut state, ALICE, castle, 0).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::White), 1);
}

#[test]
fn castle_ardenvale_creates_a_white_human() {
    let mut state = game();
    let castle = permanent(&mut state, ALICE, CASTLE);
    add_mana(&mut state, ALICE, ManaType::White, 4);

    let payment = [
        paid(ManaType::White, 2),
        paid(ManaType::White, 1),
        paid(ManaType::White, 1),
    ];
    activate_ability(&mut state, ALICE, castle, SECOND_ABILITY, vec![], &payment).unwrap();
    resolve(&mut state);

    let humans = tokens_named(&state, "Human");
    assert_eq!(humans.len(), 1);
    let human = state.effective_card(humans[0]).unwrap();
    assert_eq!((human.power, human.toughness), (Some(1), Some(1)));
    assert_eq!(human.colors, [Color::White]);
    assert!(is_tapped(&state, castle));
}

#[test]
fn cori_mountain_monastery_enters_untapped_beside_an_island_or_a_plains() {
    for land in ["Island", "Plains"] {
        let mut state = game();
        permanent(&mut state, ALICE, land);

        let monastery = play(&mut state, MONASTERY);

        assert!(!is_tapped(&state, monastery), "{land}");
    }
}

#[test]
fn cori_mountain_monastery_enters_tapped_beside_a_mountain() {
    let mut state = game();
    permanent(&mut state, ALICE, "Mountain");

    let monastery = play(&mut state, MONASTERY);

    assert!(is_tapped(&state, monastery));
}

#[test]
fn cori_mountain_monastery_exiles_the_top_card_to_play_until_the_end_of_the_next_turn() {
    let mut state = game();
    let monastery = permanent(&mut state, ALICE, MONASTERY);
    let cards = in_library(&mut state, ALICE, &["Lightning Bolt", "Plains"]);
    add_mana(&mut state, ALICE, ManaType::Red, 4);

    activate_ability(
        &mut state,
        ALICE,
        monastery,
        SECOND_ABILITY,
        vec![],
        &monastery_payment(),
    )
    .unwrap();
    resolve(&mut state);

    let plains = cards[1];
    assert_eq!(zone_of(&state, plains), Some(ZoneType::Exile));
    assert_eq!(library(&state, ALICE), [cards[0]]);
    assert!(state.may_play_from_exile(ALICE, plains));
    assert!(!state.may_play_from_exile(BOB, plains));
    play_land(&mut state, ALICE, plains).unwrap();
    assert!(is_on_battlefield(&state, plains));
}

#[test]
fn the_card_cori_mountain_monastery_exiled_stays_playable_through_the_next_turn_of_its_controller()
{
    let mut state = game();
    let monastery = permanent(&mut state, ALICE, MONASTERY);
    let bolt = in_library(&mut state, ALICE, &["Lightning Bolt"])[0];
    add_mana(&mut state, ALICE, ManaType::Red, 4);
    activate_ability(
        &mut state,
        ALICE,
        monastery,
        SECOND_ABILITY,
        vec![],
        &monastery_payment(),
    )
    .unwrap();
    resolve(&mut state);

    end_turn(&mut state);
    assert!(state.may_cast_from_exile(ALICE, bolt), "Bob's turn");
    end_turn(&mut state);
    assert!(state.may_cast_from_exile(ALICE, bolt), "Alice's next turn");
    end_turn(&mut state);
    assert!(!state.may_cast_from_exile(ALICE, bolt));
}

#[test]
fn sunken_citadel_asks_for_a_color_and_enters_tapped() {
    let mut state = game();

    let citadel = play(&mut state, CITADEL);
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert_eq!(
        decision.kind,
        DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options: ["White", "Blue", "Black", "Red", "Green"]
                .map(String::from)
                .to_vec(),
        }
    );
    assert!(!is_on_battlefield(&state, citadel));
    choose(&mut state, ALICE, RED_OPTION);

    assert!(is_on_battlefield(&state, citadel));
    assert!(is_tapped(&state, citadel));
    assert_eq!(
        state.objects[&citadel].counter_count(&chosen_color_counter(Color::Red)),
        1
    );
    assert_eq!(state.lands_played_this_turn, 1);
}

#[test]
fn sunken_citadel_adds_one_mana_of_the_chosen_color_only() {
    let mut state = game();
    let citadel = citadel_with_red(&mut state);

    assert_illegal(
        activate_mana_ability(&mut state, ALICE, citadel, CITADEL_WHITE),
        ACTIVATION_CONDITION_UNMET,
    );
    activate_mana_ability(&mut state, ALICE, citadel, CITADEL_RED).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Red), 1);
}

#[test]
fn the_two_mana_of_sunken_citadel_pays_for_an_ability_of_a_land() {
    let mut state = game();
    let citadel = citadel_with_red(&mut state);
    let field = permanent(&mut state, ALICE, FIELD_OF_RUIN);
    let tower = permanent(&mut state, BOB, "Urza's Tower");

    activate_mana_ability(&mut state, ALICE, citadel, CITADEL_TWO_RED).unwrap();
    assert_eq!(land_mana(&state, ALICE, ManaType::Red), 2);
    assert_eq!(pool(&state, ALICE, ManaType::Red), 0);
    activate_ability(
        &mut state,
        ALICE,
        field,
        SECOND_ABILITY,
        vec![object(tower)],
        &[paid(ManaType::Red, 2)],
    )
    .unwrap();

    assert_eq!(land_mana(&state, ALICE, ManaType::Red), 0);
    assert_eq!(graveyard(&state, ALICE), [field]);
}

#[test]
fn the_two_mana_of_sunken_citadel_does_not_pay_for_a_spell() {
    let mut state = game();
    let citadel = citadel_with_red(&mut state);
    let wildfire = in_hand(&mut state, ALICE, "Cleansing Wildfire");
    let tower = permanent(&mut state, BOB, "Urza's Tower");

    activate_mana_ability(&mut state, ALICE, citadel, CITADEL_TWO_RED).unwrap();

    assert!(cast(&mut state, ALICE, wildfire, vec![object(tower)]).is_err());
    assert!(is_on_battlefield(&state, tower));
}

#[test]
fn the_two_mana_of_sunken_citadel_does_not_pay_for_an_ability_of_an_enchantment() {
    let mut state = game();
    let citadel = citadel_with_red(&mut state);
    let noon = permanent(&mut state, ALICE, "High Noon");
    add_mana(&mut state, ALICE, ManaType::White, 4);

    activate_mana_ability(&mut state, ALICE, citadel, CITADEL_TWO_RED).unwrap();
    let payment = [paid(ManaType::White, 4), paid(ManaType::Red, 1)];
    let ping = activate_ability(&mut state, ALICE, noon, 0, vec![object(citadel)], &payment);

    assert!(ping.is_err());
    assert!(is_on_battlefield(&state, noon));
}

#[test]
fn field_of_ruin_destroys_a_nonbasic_land_and_each_player_searches_for_a_basic_land() {
    let mut state = game();
    let field = permanent(&mut state, ALICE, FIELD_OF_RUIN);
    let tower = permanent(&mut state, BOB, "Urza's Tower");
    let plains = in_library(&mut state, ALICE, &["Plains"])[0];
    let theirs = in_library(&mut state, BOB, &["Sacred Foundry", "Mountain"]);
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    activate_ability(
        &mut state,
        ALICE,
        field,
        SECOND_ABILITY,
        vec![object(tower)],
        &[paid(ManaType::Colorless, 2)],
    )
    .unwrap();
    assert_eq!(graveyard(&state, ALICE), [field]);
    resolve(&mut state);
    assert_eq!(graveyard(&state, BOB), [tower]);
    choose(&mut state, BOB, "Mountain");
    choose(&mut state, ALICE, "Plains");

    assert!(is_on_battlefield(&state, theirs[1]));
    assert!(!is_tapped(&state, theirs[1]));
    assert_eq!(state.objects[&theirs[1]].controller(), BOB);
    assert!(is_on_battlefield(&state, plains));
    assert!(!is_tapped(&state, plains));
    assert_eq!(library(&state, BOB), [theirs[0]]);
    assert!(state.pending_decision.is_none());
}

#[test]
fn field_of_ruin_targets_only_a_nonbasic_land_an_opponent_controls() {
    let mut state = game();
    let field = permanent(&mut state, ALICE, FIELD_OF_RUIN);
    let basic = permanent(&mut state, BOB, "Mountain");
    let mine = permanent(&mut state, ALICE, "Sacred Foundry");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    for target in [basic, mine] {
        let destroy = activate_ability(
            &mut state,
            ALICE,
            field,
            SECOND_ABILITY,
            vec![object(target)],
            &[paid(ManaType::Colorless, 2)],
        );
        assert!(destroy.is_err());
    }
    assert!(is_on_battlefield(&state, field));
}

#[test]
fn each_player_may_decline_the_search_of_demolition_field() {
    let mut state = game();
    let field = permanent(&mut state, ALICE, DEMOLITION_FIELD);
    let tower = permanent(&mut state, BOB, "Urza's Tower");
    let plains = in_library(&mut state, ALICE, &["Plains"])[0];
    let mountain = in_library(&mut state, BOB, &["Mountain"])[0];
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);
    bobs_turn(&mut state);
    alice_has_priority(&mut state);

    activate_ability(
        &mut state,
        ALICE,
        field,
        SECOND_ABILITY,
        vec![object(tower)],
        &[paid(ManaType::Colorless, 2)],
    )
    .unwrap();
    resolve(&mut state);
    assert_eq!(graveyard(&state, BOB), [tower]);
    no(&mut state, BOB);
    yes(&mut state, ALICE);
    choose(&mut state, ALICE, "Plains");

    assert_eq!(library(&state, BOB), [mountain]);
    assert!(is_on_battlefield(&state, plains));
    assert!(!is_tapped(&state, plains));
    assert!(state.pending_decision.is_none());
}
