//! `bots/contract/card_features.csv` must hold the feature vector of every
//! card table row, computed from the registry. No two rows that behave
//! differently may share a vector, and no two paths the registry emits may
//! land in the same buckets, so two cards that differ in one field always
//! differ in their vectors. Within one `features_version` the table only
//! grows: rows already in the lock never change. With
//! `MTG_CONTRACT_REGENERATE` set, the tests rewrite the table, its lock,
//! `card_features_audit.md` and `card_modules.csv` instead of comparing
//! them, and refuse to change a locked row unless `features_version` moved.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use mtg_bots_contract::constants::{card_feature, FEATURES_VERSION, F_CARD};
use mtg_bots_contract::features::{
    amount_paths, bucket, paths, render, render_lock, semantic, CardFeatures, FeatureLock,
    FeatureSource, EXTENDED_KEY, TEXT_KEYS,
};
use mtg_bots_contract::ids::{CardId, CardTable};
use mtg_bots_contract::modules;
use serde_json::Value;

use super::card_modules::module_variants;
use super::card_rows::{row_sources, RowSource};
use super::module_words::module_within;

const REGENERATE_VAR: &str = "MTG_CONTRACT_REGENERATE";
const CONTRACT_DIR: &str = "../bots/contract";
const TABLE_FILE: &str = "card_features.csv";
const LOCK_FILE: &str = "card_features.lock";
const AUDIT_FILE: &str = "card_features_audit.md";
const WRITE: &str = "writing to a String cannot fail";
const NEAREST_PAIRS: usize = 15;
const PATH_KIND: &str = "path";
const AMOUNT_KIND: &str = "amount";
const LINE_END: char = '\n';
const PATH_SEPARATOR: char = '/';
/// The mark between the `#<position>` and the last two segments of a path
/// hashed as an index-tagged suffix.
const INDEX_SUFFIX_MARK: char = '|';
const MODULES_FILE: &str = "card_modules.csv";
const VALUE_MARK: char = '=';
/// The keys whose values are subtypes, words printed on a type line.
const PRINTED_WORD_KEYS: [&str; 2] = ["subtypes", "HasSubtype"];
/// Segments that are a module's name or hold one as a word part, and are
/// rules words or the effect of one card. Each has the rows reviewed to carry
/// it and the reason the segment says what the card does rather than which
/// deck family it belongs to. Another row that emits the segment fails the
/// test until it is reviewed.
const MODULE_WORD_JUDGMENTS: [(&str, &[&str], &str); 8] = [
    (
        "=Domain",
        &["Leyline Binding", "Scion of Draco"],
        "CR 207.2c: domain counts the basic land types among the lands a player controls",
    ),
    (
        "=LivingEnd",
        &["Living End"],
        "Living End's spell effect, which only Living End has, so the value says no more than its id",
    ),
    (
        "=SetPTToDomain",
        &["Territorial Kavu"],
        "CR 207.2c: the power and toughness equal the card's domain count",
    ),
    (
        "=EldraziSpellOrAbility",
        &["Eldrazi Temple"],
        "CR 205.3m: the mana spends only on spells and abilities of the Eldrazi creature type",
    ),
    (
        "=LandsYouControlEnterUntapped",
        &["Spelunking"],
        "Spelunking's effect, which makes lands its controller puts onto the battlefield enter untapped",
    ),
    (
        "ControlPermanent",
        &[
            "Arena of Glory",
            "Ba Sing Se",
            "Birthing Ritual",
            "Castle Ardenvale",
            "Cori Mountain Monastery",
            "Fanatic of Rhonas",
            "Monumental Henge",
            "Stubborn Denial",
            "Theorist's Sanctum",
            "token:Fanatic of Rhonas",
        ],
        "CR 110.2: a condition that the player controls a matching permanent",
    ),
    (
        "ControlPermanentOtherThanSource",
        &["Ajani, Nacatl Pariah", "Ral, Monsoon Mage"],
        "CR 110.2: a condition that the player controls a matching permanent other than the source",
    ),
    (
        "entry",
        &[
            "Flusterstorm",
            "Hexing Squelcher",
            "Jwari Disruption",
            "Metallic Rebuke",
            "Mystical Dispute",
            "Sire of Seven Deaths",
            "Spell Pierce",
            "Stubborn Denial",
        ],
        "CR 405.1: the spell or ability on the stack that a counter effect targets",
    ),
];

/// Rows that share a vector and behave the same, by their sorted names,
/// with the reason sharing is right.
const SAME_BEHAVIOR: &[(&[&str], &str)] = &[
    (
        &["Elvish Mystic", "Llanowar Elves"],
        "both are a 1/1 Elf Druid for {G} that taps for {G}, so the id embedding alone tells them apart",
    ),
    (
        &["Grizzly Bears", "Runeclaw Bear"],
        "both are a vanilla 2/2 Bear for {1}{G}",
    ),
    (
        &["Reckless Impulse", "Wrenn's Resolve"],
        "both are a {1}{R} sorcery that exiles the top two cards and lets you play them until the end of your next turn",
    ),
];

fn regenerating() -> bool {
    env::var_os(REGENERATE_VAR).is_some()
}

fn contract_file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(CONTRACT_DIR)
        .join(name)
}

fn committed(name: &str) -> String {
    fs::read_to_string(contract_file(name)).unwrap_or_default()
}

/// Writes the file when regenerating, else compares it with the committed
/// one.
fn assert_file(name: &str, text: &str) {
    let path = contract_file(name);
    if regenerating() {
        fs::write(&path, text).expect("the contract directory is writable");
    }
    assert!(
        committed(name) == text,
        "{name} is stale; run the engine tests with {REGENERATE_VAR}=1 to append new rows"
    );
}

/// The first row of `committed` the computed table changes, among the rows
/// its lock holds, when the lock is for this `features_version`.
fn changed_locked_row(text: &str) -> Option<usize> {
    let lock = FeatureLock::parse(&committed(LOCK_FILE)).ok()?;
    if lock.features_version != FEATURES_VERSION {
        return None;
    }
    let old = committed(TABLE_FILE);
    let mut old_rows = old.split(LINE_END).skip(1);
    let mut new_rows = text.split(LINE_END).skip(1);
    (0..lock.lock.rows).find(|_| old_rows.next() != new_rows.next())
}

struct Row {
    name: String,
    source: RowSource,
    features: CardFeatures,
}

fn feature_source(source: &RowSource) -> FeatureSource<'_> {
    match source {
        RowSource::Pad => FeatureSource::Pad,
        RowSource::UnknownCard => FeatureSource::UnknownCard,
        RowSource::Card(card) => FeatureSource::Card(card),
        RowSource::Token(token) => FeatureSource::Token(token),
        RowSource::CreatureType(name) => FeatureSource::CreatureType(name),
    }
}

fn rows() -> Vec<Row> {
    let table = CardTable::embedded().expect("card_ids.csv matches its lock");
    let sources = row_sources(&table)
        .unwrap_or_else(|row| panic!("the registry has no definition for card table row {row:?}"));
    sources
        .into_iter()
        .enumerate()
        .map(|(position, source)| {
            let id = CardId(u32::try_from(position).expect("the card table fits a u32"));
            Row {
                name: table.name(id).expect("a row").to_owned(),
                features: CardFeatures::of(feature_source(&source)),
                source,
            }
        })
        .collect()
}

/// What a row does, with display text and namespace layers removed, so two
/// rows that play the same compare equal.
fn behavior(source: &RowSource) -> RowSource {
    match source {
        RowSource::Card(card) => RowSource::Card(semantic(card)),
        RowSource::Token(token) => RowSource::Token(semantic(token)),
        RowSource::Pad | RowSource::UnknownCard | RowSource::CreatureType(_) => source.clone(),
    }
}

fn distance(left: &CardFeatures, right: &CardFeatures) -> i64 {
    left.values()
        .iter()
        .zip(right.values())
        .map(|(left, right)| (left - right).abs())
        .sum()
}

/// The rows that share each vector, for vectors more than one row has.
fn shared_vectors(rows: &[Row]) -> Vec<Vec<&Row>> {
    let mut groups: BTreeMap<&[i64; F_CARD], Vec<&Row>> = BTreeMap::new();
    for row in rows {
        groups.entry(row.features.values()).or_default().push(row);
    }
    groups
        .into_values()
        .filter(|group| group.len() > 1)
        .collect()
}

fn group_names(group: &[&Row]) -> Vec<String> {
    let mut names: Vec<String> = group.iter().map(|row| row.name.clone()).collect();
    names.sort_unstable();
    names
}

fn judgment(names: &[String]) -> Option<&'static str> {
    SAME_BEHAVIOR
        .iter()
        .find(|(listed, _)| listed.iter().copied().eq(names.iter().map(String::as_str)))
        .map(|(_, reason)| *reason)
}

/// Every path of one kind the card and token rows emit, with the rows that
/// emit it.
fn path_rows(rows: &[Row], emitted: fn(&Value) -> Vec<String>) -> BTreeMap<String, BTreeSet<&str>> {
    let mut found: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for row in rows {
        if let RowSource::Card(card) | RowSource::Token(card) = &row.source {
            for path in emitted(card) {
                found.entry(path).or_default().insert(row.name.as_str());
            }
        }
    }
    found
}

/// The columns one path adds to, sorted, as a multiset.
fn path_buckets(kind: &str, width: usize, path: &str) -> Vec<usize> {
    let mut buckets: Vec<usize> = (0..card_feature::HASHES_PER_PATH)
        .map(|hash| bucket(kind, path, hash, width))
        .collect();
    buckets.sort_unstable();
    buckets
}

/// The paths that land in the same buckets as another path of their kind.
/// Two cards that differ only by one such path would share a vector.
fn colliding<'a>(
    found: &'a BTreeMap<String, BTreeSet<&str>>,
    kind: &str,
    width: usize,
) -> Vec<Vec<&'a String>> {
    let mut by_buckets: BTreeMap<Vec<usize>, Vec<&String>> = BTreeMap::new();
    for path in found.keys() {
        by_buckets
            .entry(path_buckets(kind, width, path))
            .or_default()
            .push(path);
    }
    by_buckets
        .into_values()
        .filter(|paths| paths.len() > 1)
        .collect()
}

/// The average number of distinct paths that add to one bucket.
fn paths_per_bucket(paths: usize, width: usize) -> f64 {
    let hashed = u32::try_from(paths * card_feature::HASHES_PER_PATH).expect("small");
    f64::from(hashed) / f64::from(u32::try_from(width).expect("small"))
}

fn audit(rows: &[Row]) -> (String, Vec<String>) {
    let mut failures = vec![];
    let mut report = String::new();
    let shared = shared_vectors(rows);
    let distinct: BTreeSet<&[i64; F_CARD]> = rows.iter().map(|row| row.features.values()).collect();
    writeln!(report, "# Card feature collision audit\n").expect(WRITE);
    writeln!(
        report,
        "Generated by `engine/src/soak/tests_card_features.rs` from the card registry. \
         Rows: {}. Distinct vectors: {}. Width: {F_CARD}.\n",
        rows.len(),
        distinct.len()
    )
    .expect(WRITE);

    writeln!(report, "## Rows that share a vector\n").expect(WRITE);
    if shared.is_empty() {
        writeln!(report, "None.\n").expect(WRITE);
    }
    for group in &shared {
        let names = group_names(group);
        let behaviors: BTreeSet<String> = group
            .iter()
            .map(|row| format!("{:?}", behavior(&row.source)))
            .collect();
        let verdict = if behaviors.len() > 1 {
            failures.push(format!("{names:?} behave differently and share a vector"));
            "different behavior: the walker must separate these".to_owned()
        } else if let Some(reason) = judgment(&names) {
            format!("same behavior: {reason}")
        } else {
            failures.push(format!(
                "{names:?} share a vector and have no judgment in SAME_BEHAVIOR"
            ));
            "same behavior, no judgment recorded".to_owned()
        };
        writeln!(report, "- {}: {verdict}", names.join(", ")).expect(WRITE);
    }

    writeln!(
        report,
        "\n## Nearest rows that behave differently\n\n\
         The smallest L1 distances between raw vectors of card and token rows that behave \
         differently.\n\n\
         | Distance | Rows |\n|---|---|"
    )
    .expect(WRITE);
    let described: Vec<&Row> = rows
        .iter()
        .filter(|row| matches!(row.source, RowSource::Card(_) | RowSource::Token(_)))
        .collect();
    let mut pairs = vec![];
    for (index, left) in described.iter().enumerate() {
        for right in &described[index + 1..] {
            if behavior(&left.source) != behavior(&right.source) {
                pairs.push((
                    distance(&left.features, &right.features),
                    &left.name,
                    &right.name,
                ));
            }
        }
    }
    pairs.sort();
    for (gap, left, right) in pairs.iter().take(NEAREST_PAIRS) {
        writeln!(report, "| {gap} | {left}, {right} |").expect(WRITE);
    }

    let kinds = [
        (PATH_KIND, card_feature::PATH_WIDTH, path_rows(rows, paths)),
        (
            AMOUNT_KIND,
            card_feature::AMOUNT_WIDTH,
            path_rows(rows, amount_paths),
        ),
    ];
    writeln!(
        report,
        "\n## Paths per bucket\n\n\
         Each path adds to {} buckets of its kind.\n\n\
         | Kind | Distinct paths | Buckets | Paths per bucket |\n|---|---|---|---|",
        card_feature::HASHES_PER_PATH
    )
    .expect(WRITE);
    for (kind, width, found) in &kinds {
        writeln!(
            report,
            "| {kind} | {} | {width} | {:.2} |",
            found.len(),
            paths_per_bucket(found.len(), *width)
        )
        .expect(WRITE);
    }
    writeln!(
        report,
        "\n## Paths that land in the same buckets\n\n\
         Two cards that differ only by two such paths would share a vector, so the test fails on \
         any.\n"
    )
    .expect(WRITE);
    let mut any = false;
    for (kind, width, found) in &kinds {
        for paths in colliding(found, kind, *width) {
            any = true;
            let listed: Vec<String> = paths.iter().map(|path| format!("`{path}`")).collect();
            failures.push(format!("{kind} paths {listed:?} land in the same buckets"));
            writeln!(report, "- {kind}: {}", listed.join(", ")).expect(WRITE);
        }
    }
    if !any {
        writeln!(report, "None.").expect(WRITE);
    }
    (report, failures)
}

#[test]
fn the_card_feature_table_matches_the_registry() {
    let rows = rows();
    let features: Vec<CardFeatures> = rows.iter().map(|row| row.features.clone()).collect();
    let text = render(&features);
    if regenerating() {
        if let Some(row) = changed_locked_row(&text) {
            panic!(
                "row {row} ({}) is in card_features.lock for features_version {FEATURES_VERSION}; \
                 an existing row changes only with a features_version bump",
                rows[row].name
            );
        }
    }
    assert_file(TABLE_FILE, &text);
    assert_file(LOCK_FILE, &render_lock(&text, features.len()));
}

#[test]
fn existing_rows_never_change_within_a_features_version() {
    let rows = rows();
    let features: Vec<CardFeatures> = rows.iter().map(|row| row.features.clone()).collect();
    let lock = FeatureLock::parse(&committed(LOCK_FILE)).expect("card_features.lock parses");
    assert_eq!(
        lock.features_version, FEATURES_VERSION,
        "card_features.lock is for another features_version; regenerate the table"
    );
    if let Some(row) = changed_locked_row(&render(&features)) {
        panic!(
            "row {row} ({}) changed; an existing row changes only with a features_version bump",
            rows[row].name
        );
    }
}

/// `card_modules.csv` must name every module variant the engine source
/// declares, or that module's name reaches the vector.
#[test]
fn the_module_list_matches_the_engine_source() {
    let text = modules::render(&module_variants());
    assert_file(MODULES_FILE, &text);
    assert_eq!(
        modules::parse(&text).expect("a rendered module list parses"),
        modules::embedded(),
        "card_modules.csv changed; rebuild so the contract crate embeds it"
    );
}

/// No segment and no `=value` of any path a card or token row emits is a
/// module name or holds one as a word part, as `ReanimatorPersist` would, so
/// a card's vector never tells which module implements it.
/// A printed subtype is a rules word that can share a module's name, as the
/// Eldrazi creature type does (CR 205.3m), so a subtype value is left out,
/// and so is each value `MODULE_WORD_JUDGMENTS` lists.
#[test]
fn module_names_and_display_text_never_reach_the_vector() {
    let names: BTreeSet<&str> = modules::names().collect();
    let mut found = vec![];
    for row in rows() {
        if let RowSource::Card(card) | RowSource::Token(card) = &row.source {
            for path in paths(card) {
                let segments: Vec<&str> = path
                    .split(PATH_SEPARATOR)
                    .map(|segment| {
                        segment
                            .split_once(INDEX_SUFFIX_MARK)
                            .map_or(segment, |(_, rest)| rest)
                    })
                    .collect();
                for (position, segment) in segments.iter().enumerate() {
                    let value = segment.strip_prefix(VALUE_MARK);
                    let printed = value.is_some()
                        && position > 0
                        && PRINTED_WORD_KEYS.contains(&segments[position - 1]);
                    let word = value.unwrap_or(segment);
                    let judged = MODULE_WORD_JUDGMENTS.iter().any(|(judged, rows, _)| {
                        judged == segment && rows.contains(&row.name.as_str())
                    });
                    let leak = *segment == EXTENDED_KEY
                        || TEXT_KEYS.contains(segment)
                        || (!printed
                            && !judged
                            && module_within(word, names.iter().copied()).is_some());
                    if leak {
                        found.push(format!("{}: {path}", row.name));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn every_row_is_recognized() {
    let rows = rows();
    let unrecognized: Vec<&str> = rows
        .iter()
        .filter(|row| row.features.values()[card_feature::UNRECOGNIZED] != 0)
        .map(|row| row.name.as_str())
        .collect();
    assert!(
        unrecognized.is_empty(),
        "the feature walker does not know a value of {unrecognized:?}; add it to features.rs"
    );
}

#[test]
fn no_two_rows_that_behave_differently_share_a_vector() {
    let (report, failures) = audit(&rows());
    assert_file(AUDIT_FILE, &report);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// With one bucket every path collides, so the audit must name a pair of
/// paths that differ in one field: a damage spell against the same spell
/// with another target kind.
#[test]
fn the_audit_names_two_paths_that_share_buckets() {
    let one_field = [
        "spell_effect/DealDamage/target/=AnyTarget",
        "spell_effect/DealDamage/target/=Creature",
    ];
    let found: BTreeMap<String, BTreeSet<&str>> = one_field
        .iter()
        .map(|path| ((*path).to_owned(), BTreeSet::new()))
        .collect();
    let single_bucket = 1;
    assert_eq!(colliding(&found, PATH_KIND, single_bucket).len(), 1);
    assert!(colliding(&found, PATH_KIND, card_feature::PATH_WIDTH).is_empty());
}
