use super::{put_copy_on_stack, CopyOriginal};
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::ALICE;
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::zone::ZoneType;

#[test]
fn a_copy_keeps_the_target_epochs_of_the_spell_it_copies() {
    let mut state = two_player_game();
    let target = add_creature(&mut state, ALICE, 2, 2);
    let original = add_object(
        &mut state,
        ALICE,
        card_by_name("Lightning Bolt").unwrap().clone(),
    );
    state.push_to_stack(StackEntry::spell(
        original,
        ALICE,
        vec![SpellTarget::Object(target)],
        0,
    ));
    let epochs = state.stack.entry(original).unwrap().target_epochs.clone();
    assert_eq!(epochs, vec![Some(0)]);

    state.move_object(target, ZoneType::Exile);
    state.move_onto_battlefield(target, &ALICE.to_string());
    assert_ne!(state.objects[&target].zone_timestamp, 0);

    let targets = vec![SpellTarget::Object(target)];
    let copy = {
        let original = CopyOriginal {
            spell: original,
            targets: &targets,
            x: 0,
        };
        put_copy_on_stack(&mut state, &original, &ALICE.to_string()).unwrap()
    };

    assert_eq!(state.stack.entry(copy).unwrap().target_epochs, epochs);
}
