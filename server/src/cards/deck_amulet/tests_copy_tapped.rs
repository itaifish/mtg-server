use super::tests_support::{enter_primeval_titan, mode_options};
use crate::cards::tests_amulet_lands::choose_named;
use crate::cards::tests_support::{answer, game, in_library, permanent, ALICE};
use crate::game::state::DecisionAnswer;

const COPY_NOTHING: [u32; 0] = [];

/// CR 110.5b, 614.1c: Primeval Titan puts Vesuva onto the battlefield
/// tapped. A Vesuva that copies nothing still enters tapped.
#[test]
fn a_vesuva_put_onto_the_battlefield_tapped_that_copies_nothing_enters_tapped() {
    let mut state = game();
    permanent(&mut state, ALICE, "Forest");
    let found = in_library(&mut state, ALICE, &["Forest", "Vesuva"]);
    let vesuva = found[1];
    enter_primeval_titan(&mut state);
    choose_named(&mut state, ALICE, "Vesuva");
    choose_named(&mut state, ALICE, "Forest");

    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(COPY_NOTHING.to_vec()),
    );

    assert!(state.battlefield.contains(&vesuva));
    assert_eq!(state.objects[&vesuva].definition.name, "Vesuva");
    assert!(state.objects[&vesuva].tapped);
}

/// CR 603.6a, 707.2: a Forest found by the same search enters at the same
/// time as Vesuva, so Vesuva cannot copy it.
#[test]
fn vesuva_cannot_copy_a_land_that_enters_at_the_same_time() {
    let mut state = game();
    let forest = permanent(&mut state, ALICE, "Forest");
    let found = in_library(&mut state, ALICE, &["Vesuva", "Forest"]);
    let vesuva = found[0];
    enter_primeval_titan(&mut state);
    choose_named(&mut state, ALICE, "Forest");
    choose_named(&mut state, ALICE, "Vesuva");

    assert_eq!(mode_options(&state), vec!["Forest".to_string()]);
    choose_named(&mut state, ALICE, "Forest");

    assert!(state.battlefield.contains(&forest));
    assert!(state.battlefield.contains(&found[1]));
    assert_eq!(state.objects[&vesuva].definition.name, "Forest");
    assert!(state.objects[&vesuva].tapped);
}
