use super::tests_creatures::{colorless_land, STARTING_LIFE};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, custom_permanent, game, graveyard, hand, in_hand,
    in_library, life, object, permanent, player, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::check_state_and_triggers;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind};

#[test]
fn glaring_fleshraker_makes_a_spawn_for_a_colorless_spell_and_pings_when_it_enters() {
    let mut state = game();
    permanent(&mut state, ALICE, "Glaring Fleshraker");
    let trinisphere = in_hand(&mut state, ALICE, "Trinisphere");
    add_mana(&mut state, ALICE, ManaType::Colorless, 3);

    cast(&mut state, ALICE, trinisphere, vec![]).unwrap();
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    assert_eq!(tokens_named(&state, "Eldrazi Spawn").len(), 1);

    // The Spawn is another colorless creature that entered.
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn glaring_fleshraker_ignores_a_colored_spell() {
    let mut state = game();
    permanent(&mut state, ALICE, "Glaring Fleshraker");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();

    assert_eq!(state.stack.len(), 1);
}

#[test]
fn thought_knot_seer_exiles_a_nonland_card_and_gives_a_card_back_when_it_leaves() {
    let mut state = game();
    in_hand(&mut state, BOB, "Plains");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let forest = in_library(&mut state, BOB, &["Forest"])[0];
    let seer = in_hand(&mut state, ALICE, "Thought-Knot Seer");
    add_mana(&mut state, ALICE, ManaType::Colorless, 4);

    cast(&mut state, ALICE, seer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert_eq!(
        decision.kind,
        DecisionKind::ChooseObjects {
            min: 1,
            max: 1,
            legal: vec![object(bolt)],
            reveal_hidden: true,
            allow_repeats: false,
        }
    );
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bolt)]),
    );
    assert!(state.exile.contains(&bolt));

    state.send_to_graveyard(seer);
    check_state_and_triggers(&mut state);
    resolve(&mut state);
    assert!(hand(&state, BOB).contains(&forest));
}

#[test]
fn devourer_of_destiny_exiles_a_colored_permanent_when_it_is_cast() {
    let mut state = game();
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    permanent(&mut state, BOB, "Trinisphere");
    let devourer = in_hand(&mut state, ALICE, "Devourer of Destiny");
    add_mana(&mut state, ALICE, ManaType::Colorless, 7);

    cast(&mut state, ALICE, devourer, vec![]).unwrap();
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);

    // CR 603.3: the ability resolves before the spell that caused it.
    assert!(state.exile.contains(&lions));
    assert!(state.stack.contains(&devourer));
    resolve(&mut state);
    assert!(state.battlefield.contains(&devourer));
}

#[test]
fn ulamog_exiles_two_permanents_when_cast_and_twenty_cards_when_it_attacks() {
    let mut state = game();
    let lions = permanent(&mut state, BOB, "Savannah Lions");
    let plains = permanent(&mut state, BOB, "Plains");
    in_library(&mut state, BOB, &["Forest"; 25]);
    let ulamog = in_hand(&mut state, ALICE, "Ulamog, the Ceaseless Hunger");
    add_mana(&mut state, ALICE, ManaType::Colorless, 10);

    cast(&mut state, ALICE, ulamog, vec![]).unwrap();
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(lions), object(plains)]),
    );
    resolve(&mut state);
    assert!(state.exile.contains(&lions) && state.exile.contains(&plains));
    resolve(&mut state);
    assert!(state.has_effective_keyword(ulamog, &Keyword::Indestructible));

    state.objects.get_mut(&ulamog).unwrap().summoning_sick = false;
    attack_bob(&mut state, &[ulamog]);
    resolve(&mut state);
    assert_eq!(state.player_zones[BOB].library.len(), 5);
}

#[test]
fn obsidian_charmaw_costs_less_for_colorless_lands_and_destroys_a_nonbasic_land() {
    let mut state = game();
    let first = custom_permanent(&mut state, BOB, colorless_land());
    let second = custom_permanent(&mut state, BOB, colorless_land());
    let plains = permanent(&mut state, BOB, "Plains");
    let charmaw = in_hand(&mut state, ALICE, "Obsidian Charmaw");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    let cost = for_player(&state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell { mana_cost, .. } => Some(mana_cost.symbol_strings()),
            _ => None,
        })
        .unwrap();
    assert_eq!(cost, ["{1}", "{R}", "{R}"]);

    cast(&mut state, ALICE, charmaw, vec![]).unwrap();
    resolve(&mut state);
    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        &decision.kind,
        DecisionKind::ChooseObjects { legal, .. } if *legal == vec![object(first), object(second)]
    ));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(first)]),
    );
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [first]);
    assert!(state.battlefield.contains(&plains));
    assert!(state.has_effective_keyword(charmaw, &Keyword::Flying));
}
