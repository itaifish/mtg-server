use super::{CardDefinition, CardInstance};

const OWNER: &str = "alice";
const OTHER_PLAYER: &str = "bob";

#[test]
fn new_card_is_controlled_by_its_owner() {
    let card = CardInstance::new(1, OWNER, CardDefinition::default());

    assert_eq!(card.controller(), OWNER);
}

#[test]
fn controller_can_differ_from_the_owner() {
    let mut card = CardInstance::new(1, OWNER, CardDefinition::default());
    card.controller = Some(OTHER_PLAYER.into());

    assert_eq!(card.controller(), OTHER_PLAYER);
    assert_eq!(card.owner, OWNER);
}
