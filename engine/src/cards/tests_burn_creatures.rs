use super::tests_burn_support::{
    cast_with_red, damage_marked, settle, target_if_asked, BEARS, BOLT, BOLTWAVE, LAVA_SPIKE,
    MASTODON, MOUNTAIN, SPELL_DAMAGE, STARTING_LIFE,
};
use super::tests_ponza_support::library;
use super::tests_support::{
    add_mana, attack_bob, cast, game, hand, in_hand, in_library, life, object, permanent, player,
    resolve, ALICE, BOB,
};
use crate::engine::actions::check_state_and_triggers;
use crate::game::event::DamageTarget;
use crate::game::mana::ManaType;

const GUIDE: &str = "Goblin Guide";
const EIDOLON: &str = "Eidolon of the Great Revel";
const INCINERATOR: &str = "Chandra's Incinerator";
const WRATH: &str = "Wrath of God";
const ONE_RED: u32 = 1;
const WRATH_MANA: u32 = 4;
const EIDOLON_DAMAGE: i32 = 2;
const INCINERATOR_MANA_AFTER_BOLTWAVE: u32 = 3;
const COMBAT_DAMAGE: u32 = 2;

// CR 701.20a: the defending player reveals the card, and a land card goes
// to that player's hand.
#[test]
fn goblin_guide_gives_the_defending_player_a_land_from_the_top_of_their_library() {
    let mut state = game();
    let guide = permanent(&mut state, ALICE, GUIDE);
    let top = in_library(&mut state, BOB, &[BEARS, MOUNTAIN])[1];

    attack_bob(&mut state, &[guide]);
    resolve(&mut state);

    assert!(hand(&state, BOB).contains(&top));
}

#[test]
fn goblin_guide_leaves_a_nonland_card_on_top_of_the_library() {
    let mut state = game();
    let guide = permanent(&mut state, ALICE, GUIDE);
    let top = in_library(&mut state, BOB, &[MOUNTAIN, BEARS])[1];

    attack_bob(&mut state, &[guide]);
    resolve(&mut state);

    assert_eq!(library(&state, BOB).last(), Some(&top));
    assert!(hand(&state, BOB).is_empty());
}

// "That player" is the player who cast the spell, whoever controls the
// Eidolon.
#[test]
fn eidolon_deals_two_damage_to_the_player_who_cast_a_spell_with_mana_value_three_or_less() {
    let mut state = game();
    permanent(&mut state, BOB, EIDOLON);
    let bolt = in_hand(&mut state, ALICE, BOLT);

    cast_with_red(&mut state, ALICE, bolt, ONE_RED, vec![player(BOB)]).unwrap();
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - EIDOLON_DAMAGE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
}

#[test]
fn eidolon_ignores_a_spell_with_mana_value_four() {
    let mut state = game();
    permanent(&mut state, ALICE, EIDOLON);
    let wrath = in_hand(&mut state, ALICE, WRATH);
    add_mana(&mut state, ALICE, ManaType::White, WRATH_MANA);

    cast(&mut state, ALICE, wrath, vec![]).unwrap();
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

// CR 601.2f: Boltwave dealt 3 noncombat damage to an opponent, so the
// Incinerator costs {2}{R}.
#[test]
fn chandras_incinerator_costs_less_for_the_noncombat_damage_dealt_to_opponents() {
    let mut state = game();
    let incinerator = in_hand(&mut state, ALICE, INCINERATOR);
    let boltwave = in_hand(&mut state, ALICE, BOLTWAVE);

    let before = cast_with_red(
        &mut state,
        ALICE,
        incinerator,
        INCINERATOR_MANA_AFTER_BOLTWAVE,
        vec![],
    );
    assert!(before.is_err());

    cast_with_red(&mut state, ALICE, boltwave, ONE_RED, vec![]).unwrap();
    resolve(&mut state);
    cast_with_red(&mut state, ALICE, incinerator, 0, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.battlefield.contains(&incinerator));
}

#[test]
fn combat_damage_and_damage_to_the_caster_do_not_make_the_incinerator_cheaper() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);

    state.deal_damage(bears, DamageTarget::Player(BOB.into()), COMBAT_DAMAGE, true);
    state.deal_damage(
        bears,
        DamageTarget::Player(ALICE.into()),
        COMBAT_DAMAGE,
        false,
    );

    assert_eq!(state.noncombat_damage_to_opponents_this_turn(ALICE), 0);
    assert_eq!(
        state.noncombat_damage_to_opponents_this_turn(BOB),
        COMBAT_DAMAGE
    );
}

// CR 603.2: the trigger deals as much damage as the spell dealt to the
// opponent.
#[test]
fn chandras_incinerator_deals_that_much_damage_to_a_creature_of_the_damaged_opponent() {
    let mut state = game();
    permanent(&mut state, ALICE, INCINERATOR);
    let mastodon = permanent(&mut state, BOB, MASTODON);
    let spike = in_hand(&mut state, ALICE, LAVA_SPIKE);

    cast_with_red(&mut state, ALICE, spike, ONE_RED, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    target_if_asked(&mut state, object(mastodon));
    settle(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
    assert_eq!(damage_marked(&state, mastodon), SPELL_DAMAGE as u32);
}

#[test]
fn chandras_incinerator_does_not_trigger_on_combat_damage() {
    let mut state = game();
    let incinerator = permanent(&mut state, ALICE, INCINERATOR);
    permanent(&mut state, BOB, MASTODON);

    state.deal_damage(
        incinerator,
        DamageTarget::Player(BOB.into()),
        COMBAT_DAMAGE,
        true,
    );
    check_state_and_triggers(&mut state);

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
}
