//! CR 702.62a: "Suspend 1\u{2014}{R}" exiles the card with one time counter.

use super::tests_support::definition;
use crate::engine::actions::activate::ability_description;
use crate::game::zone::ZoneType;

const RIFT_BOLT: &str = "Rift Bolt";
const SUSPEND: usize = 0;
const SUSPEND_DESCRIPTION: &str =
    "{R}, Exile this card: Suspend this card with one time counter on it";

#[test]
fn rift_bolt_suspend_names_one_time_counter() {
    let bolt = definition(RIFT_BOLT);
    let suspend = &bolt.abilities.activated[&ZoneType::Hand][SUSPEND];

    assert_eq!(ability_description(suspend), SUSPEND_DESCRIPTION);
}
