use crate::cards::tests_amulet_lands::paid;
use crate::cards::tests_support::{
    add_mana, answer, cast, game, in_hand, life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind};

const COPY_SPELL_ABILITY: usize = 1;
const BOLT_DAMAGE: i32 = 3;

/// CR 707.10c: "You may choose new targets for the copy." Mirrorpool
/// copies a Lightning Bolt aimed at Bob, and the copy is aimed at Alice.
#[test]
fn mirrorpool_lets_its_controller_choose_a_new_target_for_the_copy() {
    let mut state = game();
    let pool = permanent(&mut state, ALICE, "Mirrorpool");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    add_mana(&mut state, ALICE, ManaType::Colorless, 3);
    let colorless = [ManaType::Colorless];
    let two = [ManaType::Colorless, ManaType::Colorless];
    activate_ability(
        &mut state,
        ALICE,
        pool,
        COPY_SPELL_ABILITY,
        vec![object(bolt)],
        &paid(&[&two, &colorless]),
    )
    .unwrap();
    let alice_before = life(&state, ALICE);
    let bob_before = life(&state, BOB);

    resolve(&mut state);
    let Some(DecisionKind::ChooseObjects { legal, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone())
    else {
        panic!("the copy asks for its target");
    };
    assert!(legal.contains(&player(ALICE)));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(ALICE)]),
    );
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), alice_before - BOLT_DAMAGE);
    assert_eq!(life(&state, BOB), bob_before - BOLT_DAMAGE);
}
