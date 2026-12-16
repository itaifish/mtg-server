use crate::cards::tests_support::{answer, game, hand, in_hand, permanent, resolve, ALICE};
use crate::engine::actions::{activate_mana_ability, play_land};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind};

const MANA_ABILITY: usize = 0;
const BOUNCE_LAND: &str = "Simic Growth Chamber";
const BOUNCE_COLORS: [ManaType; 2] = [ManaType::Green, ManaType::Blue];

/// The deck's main line. CR 603.3b: Alice puts the bounce trigger on the
/// stack first, so Amulet of Vigor's untap resolves first. Alice taps the
/// untapped land for two mana (CR 605.3a). The bounce trigger targets
/// nothing and chooses a land as it resolves. The bounce land is the only
/// land Alice controls, so it returns itself.
#[test]
fn amulet_untaps_a_bounce_land_that_taps_for_two_and_then_returns_itself() {
    let mut state = game();
    let amulet = permanent(&mut state, ALICE, "Amulet of Vigor");
    let chamber = in_hand(&mut state, ALICE, BOUNCE_LAND);

    play_land(&mut state, ALICE, chamber).unwrap();
    let Some(DecisionKind::OrderObjects { objects }) = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone())
    else {
        panic!("Alice orders the bounce trigger and the Amulet trigger");
    };
    assert!(objects.contains(&amulet) && objects.contains(&chamber));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Order(vec![chamber, amulet]),
    );

    resolve(&mut state);
    assert!(!state.objects[&chamber].tapped);
    activate_mana_ability(&mut state, ALICE, chamber, MANA_ABILITY).unwrap();
    resolve(&mut state);

    assert!(hand(&state, ALICE).contains(&chamber));
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    for color in BOUNCE_COLORS {
        assert_eq!(pool.available(color), 1);
    }
}
