use mtg_engine::game::mana::{ManaPool, ManaRestriction, ManaType};
use mtg_server_sdk::model as api;

use crate::conversions::Convert;

const RESTRICTED_MANA: u32 = 2;
const RIDER_MANA: u32 = 3;

#[test]
fn mana_with_a_rider_is_listed_with_the_mana_that_pays_for_anything() {
    let mut pool = ManaPool::default();
    pool.add(ManaType::Red, 1);
    pool.add_restricted(
        ManaType::Red,
        RIDER_MANA,
        ManaRestriction::HasteForCreatureSpell,
    );

    let shown = api::ManaPoolInfo::convert(&pool);

    assert_eq!(shown.red.unrestricted, 1 + RIDER_MANA as i32);
    assert!(shown.red.restricted.is_empty());
}

#[test]
fn mana_with_a_limit_is_listed_as_restricted() {
    let mut pool = ManaPool::default();
    pool.add_restricted(
        ManaType::Colorless,
        RESTRICTED_MANA,
        ManaRestriction::EldraziSpellOrAbility,
    );

    let shown = api::ManaPoolInfo::convert(&pool);

    assert_eq!(shown.colorless.unrestricted, 0);
    assert_eq!(shown.colorless.restricted.len(), 1);
    assert_eq!(shown.colorless.restricted[0].amount, RESTRICTED_MANA as i32);
    assert_eq!(
        shown.colorless.restricted[0].restriction,
        "EldraziSpellOrAbility"
    );
}
