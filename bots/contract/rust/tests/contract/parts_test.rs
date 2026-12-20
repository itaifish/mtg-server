use mtg_bots_contract::features::{part_key, CardFeatures, PartKind};
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::parts::{header, PartId, PartTable};
use serde_json::json;

#[test]
fn the_part_table_matches_its_lock_and_starts_with_the_reserved_rows() {
    let parts = PartTable::embedded().expect("card_parts.csv matches its lock");
    assert!(parts.len() > PartId::RESERVED_KEYS.len());
    assert_eq!(parts.text().lines().next(), Some(header().as_str()));
    for (position, key) in PartId::RESERVED_KEYS.iter().enumerate() {
        assert_eq!(usize::try_from(parts.id(key).0).ok(), Some(position));
    }
}

#[test]
fn a_part_the_table_does_not_hold_is_unknown() {
    let key = part_key(PartKind::Ability, &json!({"made_up": 1}));
    assert_eq!(Tables::embedded().parts.id(&key), PartId::UNKNOWN);
}

/// The key and the vector come from what the part does, so display text and
/// the card it sits on do not change them, and the kind does.
#[test]
fn a_part_is_keyed_by_what_it_does() {
    let ability = json!({"costs": ["TapSelf"], "effect": {"DealDamage": {"amount": 1}}});
    let labelled =
        json!({"costs": ["TapSelf"], "effect": {"DealDamage": {"amount": 1}}, "label": "Ping"});
    assert_eq!(
        part_key(PartKind::Ability, &ability),
        part_key(PartKind::Ability, &labelled)
    );
    assert_ne!(
        part_key(PartKind::Ability, &ability),
        part_key(PartKind::Mode, &ability)
    );
    assert_eq!(
        CardFeatures::of_part(PartKind::Ability, &ability),
        CardFeatures::of_part(PartKind::Ability, &labelled)
    );
}
