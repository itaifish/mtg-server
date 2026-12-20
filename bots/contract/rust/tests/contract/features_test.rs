use mtg_bots_contract::constants::{card_feature, FEATURES_VERSION, F_CARD};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::features::{
    bucket, header, paths, render, render_lock, semantic, CardFeatures, FeatureLock, FeatureSource,
    FeatureTable,
};
use mtg_bots_contract::ids::{CardId, TableStamp, Tables};
use mtg_bots_contract::spec::spec;
use serde_json::{json, Value};

const FEATURE_CSV: &str = include_str!("../../../card_features.csv");
const FEATURE_LOCK: &str = include_str!("../../../card_features.lock");
const PATH_KIND: &str = "path";

fn bolt(damage: u32) -> Value {
    json!({
        "name": "Lightning Bolt",
        "oracle_id": "abc",
        "mana_cost": {"symbols": [{"Colored": "Red"}]},
        "colors": ["Red"],
        "card_types": ["Instant"],
        "subtypes": [],
        "rules_text": "Lightning Bolt deals 3 damage to any target.",
        "spell_effect": {"DealDamage": {"amount": {"Fixed": damage}, "target": "AnyTarget"}},
    })
}

fn features(card: &Value) -> CardFeatures {
    CardFeatures::of(FeatureSource::Card(card))
}

fn value(features: &CardFeatures, column: usize) -> i64 {
    features.values()[column]
}

fn path_buckets(features: &CardFeatures) -> Vec<usize> {
    (0..card_feature::PATH_WIDTH)
        .filter(|bucket| value(features, card_feature::PATH + bucket) != 0)
        .collect()
}

#[test]
fn the_embedded_table_covers_every_card_id() {
    let tables = Tables::embedded();
    assert_eq!(tables.features.len(), tables.cards.table().len());
    assert_eq!(
        tables
            .features
            .row(CardId::UNKNOWN)
            .map(|row| value(row, card_feature::UNKNOWN_CARD)),
        Some(1)
    );
    assert_eq!(
        tables.features.row(CardId::PAD).map(|row| *row.values()),
        Some([0; F_CARD])
    );
    let table = FeatureTable::parse(FEATURE_CSV, FEATURE_LOCK).expect("valid");
    assert_eq!(table.stamp(), tables.features.stamp());
}

#[test]
fn the_layout_follows_schema_json() {
    let layout = &spec().card_features;
    assert_eq!(
        F_CARD,
        layout.fixed.len() + layout.reserved_fixed + layout.path_buckets + layout.amount_buckets
    );
    assert_eq!(
        card_feature::FIXED_NAMES.as_slice(),
        layout.fixed.as_slice()
    );
    assert_eq!(header().split(',').count(), F_CARD + 1);
    assert_eq!(card_feature::HASHES_PER_PATH, layout.hashes_per_path);
}

#[test]
fn a_prefix_of_the_table_is_accepted_and_an_edited_row_is_not() {
    let table = &Tables::embedded().features;
    let prefix = table.prefix_stamp(3).expect("the table has 3 rows");
    assert!(table.check(&prefix).is_ok());
    let edited = TableStamp {
        rows: 3,
        sha256: "0".repeat(64),
    };
    assert!(matches!(
        table.check(&edited),
        Err(ContractError::TableMismatch { .. })
    ));
    assert!(matches!(
        table.prefix_stamp(table.len() + 1),
        Err(ContractError::NewerTable { .. })
    ));
}

#[test]
fn a_table_that_does_not_match_its_lock_is_rejected() {
    let rows = vec![CardFeatures::of(FeatureSource::Pad)];
    let text = render(&rows);
    let lock = render_lock(&text, rows.len());
    assert!(FeatureTable::parse(&text, &lock).is_ok());
    let longer = render(&[rows[0].clone(), rows[0].clone()]);
    assert!(matches!(
        FeatureTable::parse(&longer, &lock),
        Err(ContractError::LockMismatch { .. })
    ));
}

#[test]
fn the_fixed_columns_read_the_cost_colors_and_types() {
    let row = features(&bolt(3));
    assert_eq!(value(&row, card_feature::MANA_VALUE), 1);
    assert_eq!(value(&row, card_feature::PIP_RED), 1);
    assert_eq!(value(&row, card_feature::COLOR_RED), 1);
    assert_eq!(value(&row, card_feature::TYPE_INSTANT), 1);
    assert_eq!(value(&row, card_feature::HAS_POWER), 0);
    assert_eq!(value(&row, card_feature::UNRECOGNIZED), 0);
    let mut hybrid = bolt(3);
    hybrid["mana_cost"] = json!({"symbols": [{"Generic": 2}, {"MonocoloredHybrid": "Red"}, "X"]});
    let row = features(&hybrid);
    assert_eq!(value(&row, card_feature::MANA_VALUE), 4);
    assert_eq!(value(&row, card_feature::GENERIC), 2);
    assert_eq!(value(&row, card_feature::PIP_HYBRID), 1);
    assert_eq!(value(&row, card_feature::X), 1);
}

#[test]
fn the_name_and_text_do_not_change_the_vector() {
    let mut renamed = bolt(3);
    renamed["name"] = json!("Bolt Again");
    renamed["oracle_id"] = json!("def");
    renamed["rules_text"] = json!("Other text.");
    assert_eq!(features(&renamed), features(&bolt(3)));
}

#[test]
fn amounts_and_nested_variants_change_the_vector() {
    assert_ne!(features(&bolt(3)), features(&bolt(4)));
    let mut extended = bolt(3);
    extended["spell_effect"] =
        json!({"Extended": {"Reanimator": {"ReturnWithHaste": {"target": "Legendary"}}}});
    let mut other = bolt(3);
    other["spell_effect"] =
        json!({"Extended": {"Reanimator": {"ReturnTapped": {"target": "Legendary"}}}});
    assert_ne!(features(&extended), features(&other));
    assert_ne!(features(&extended), features(&bolt(3)));
}

/// The module an effect lives in names the preset deck it was written for,
/// so moving an effect between modules must not move the vector.
#[test]
fn namespace_layers_never_reach_the_vector() {
    let effect = json!({"ReturnWithHaste": {"target": "Legendary"}});
    let mut reanimator = bolt(3);
    reanimator["spell_effect"] = json!({"Extended": {"Reanimator": effect.clone()}});
    let mut toolbox = bolt(3);
    toolbox["spell_effect"] = json!({"Extended": {"Toolbox": effect.clone()}});
    let mut core = bolt(3);
    core["spell_effect"] = effect;
    assert_eq!(features(&reanimator), features(&toolbox));
    assert_eq!(features(&reanimator), features(&core));
    let unit = json!({"filters": [{"Extended": "OtherThanSource"}]});
    assert_eq!(semantic(&unit), json!({"filters": ["OtherThanSource"]}));
    assert!(paths(&reanimator)
        .iter()
        .all(|path| !path.contains("Reanimator")));
}

/// A module name that is not directly under `Extended` is a real variant.
#[test]
fn a_module_name_elsewhere_is_kept() {
    let layer = json!({"layer": {"Control": {"to": "You"}}});
    assert_eq!(semantic(&layer), layer);
}

#[test]
fn display_text_at_any_depth_never_reaches_the_vector() {
    let labeled = |label: &str| {
        let mut card = bolt(3);
        card["abilities"] = json!({"activated": [{
            "label": label,
            "description": label,
            "effect": {"DrawCards": {"count": {"Fixed": 1}}},
            "token": {"name": label, "power": 1},
        }]});
        card
    };
    assert_eq!(
        features(&labeled("Draw a card.")),
        features(&labeled("Other text."))
    );
}

#[test]
fn a_card_name_a_filter_selects_by_is_behavior() {
    let search = |name: &str| {
        let mut card = bolt(3);
        card["spell_effect"] = json!({"SearchLibrary": {"filter": {"name": name}}});
        card
    };
    assert_ne!(features(&search("Island")), features(&search("Forest")));
}

#[test]
fn the_lock_names_the_features_version_the_rows_were_computed_for() {
    let lock = FeatureLock::parse(FEATURE_LOCK).expect("valid");
    assert_eq!(lock.features_version, FEATURES_VERSION);
    let other = FEATURES_VERSION + 1;
    let newer = FEATURE_LOCK.replace(
        &format!("features_version {}", lock.features_version),
        &format!("features_version {other}"),
    );
    assert!(matches!(
        FeatureTable::parse(FEATURE_CSV, &newer),
        Err(ContractError::FeatureTableVersion { table, .. }) if table == other
    ));
}

#[test]
fn a_value_the_walker_does_not_know_is_counted() {
    let mut odd = bolt(3);
    odd["card_types"] = json!(["Instant", "Kindred"]);
    odd["mana_cost"] = json!({"symbols": [{"Colored": "Purple"}]});
    assert_eq!(value(&features(&odd), card_feature::UNRECOGNIZED), 2);
}

#[test]
fn a_creature_type_row_shares_buckets_with_creatures_of_that_type() {
    let elf = json!({
        "card_types": ["Creature"],
        "subtypes": ["Elf"],
        "power": 1,
        "toughness": 1,
    });
    let card = features(&elf);
    let kind = CardFeatures::of(FeatureSource::CreatureType("Elf"));
    assert_eq!(value(&kind, card_feature::CREATURE_TYPE_ROW), 1);
    assert_eq!(value(&card, card_feature::POWER), 1);
    let card_buckets = path_buckets(&card);
    assert!(path_buckets(&kind)
        .iter()
        .all(|bucket| card_buckets.contains(bucket)));
}

#[test]
fn a_token_row_is_marked() {
    let token = CardFeatures::of(FeatureSource::Token(&bolt(3)));
    assert_eq!(value(&token, card_feature::TOKEN_ROW), 1);
    assert_eq!(
        value(&token, card_feature::MANA_VALUE),
        value(&features(&bolt(3)), card_feature::MANA_VALUE)
    );
}

/// Pins the bucket rule, so a change to the hash shows up here and not as a
/// silent reshuffle of every row.
#[test]
fn the_bucket_hash_is_stable() {
    let buckets: Vec<usize> = (0..card_feature::HASHES_PER_PATH)
        .map(|hash| {
            bucket(
                PATH_KIND,
                "spell_effect/DealDamage",
                hash,
                card_feature::PATH_WIDTH,
            )
        })
        .collect();
    assert_eq!(buckets, PINNED_BUCKETS);
}

const PINNED_BUCKETS: [usize; 3] = [751, 857, 3616];
