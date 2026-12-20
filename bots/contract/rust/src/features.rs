//! The structural feature vector of every card table row, and
//! `card_features.csv`, the table of those vectors in card id order.
//!
//! The vector comes from a serialized `CardDefinition`, walked as JSON so
//! every enum variant the engine nests (an `Effect::Extended` variant inside
//! a trigger inside an ability, a target filter, a cost component) reaches
//! the vector without this crate depending on the engine. `encoder.md`
//! describes the layout and how the model reads it.

use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};

use crate::constants::{card_feature, FEATURES_VERSION, F_CARD};
use crate::error::ContractError;
use crate::ids::{hex, sha256_hex, CardId, Lock, TableStamp, LINE_END};
use crate::modules;
use crate::prefix_hash::PrefixHashes;

const FEATURES_CSV: &str = include_str!("../../card_features.csv");
const FEATURES_LOCK: &str = include_str!("../../card_features.lock");

const ID_COLUMN: &str = "id";
const LOCK_FEATURES_VERSION_KEY: &str = "features_version";
const FIELD_SEPARATOR: char = ',';
const RESERVED_FIXED_PREFIX: &str = "reserved_fixed_";
const PATH_PREFIX: &str = "path_";
const AMOUNT_PREFIX: &str = "amount_";

/// Keys that hold display text at any depth: the printed name and text, and
/// the labels, descriptions and prompts of abilities and choices. Text would
/// make the vector an id, so `semantic` drops these keys everywhere.
pub const TEXT_KEYS: [&str; 7] = [
    "description",
    "label",
    "oracle_id",
    "prompt",
    "reminder",
    "rules_text",
    "text",
];
/// A `name` is display text everywhere except under these keys, where it
/// selects cards by name, as a library search for a named card does.
const NAME_KEY: &str = "name";
const NAME_SELECTING_PARENTS: [&str; 1] = ["filter"];
/// The engine's `Effect::Extended`, `Value::Extended`, `Filter::Extended`
/// and the other `Extended` variants only say which enum holds a variant.
pub const EXTENDED_KEY: &str = "Extended";
const BACK_FACE_KEY: &str = "back_face";
const SUBTYPES_KEY: &str = "subtypes";
const MANA_COST_KEY: &str = "mana_cost";
const SYMBOLS_KEY: &str = "symbols";
const COLORS_KEY: &str = "colors";
const CARD_TYPES_KEY: &str = "card_types";
const SUPERTYPES_KEY: &str = "supertypes";
const MODAL_KEY: &str = "modal";

const PATH_SEPARATOR: &str = "/";
const INDEX_MARK: &str = "#";
const ANY_SEGMENT: &str = "*";
/// The arrays whose positions a candidate names, by the end of the path
/// that holds them (`*` matches one segment), with the number of the first
/// position. A `mode` candidate's `index` counts the options of
/// `casting/modes` from 0. An `activate_ability` candidate's `ability_index`
/// counts the activated abilities that work in the source's zone from 1.
/// Each item of these arrays adds a `#<position>` segment, so the vector says
/// which mode or ability a candidate picks.
const INDEXED_ARRAYS: [(&[&str], usize); 2] = [
    (&["modes", "options"], 0),
    (&["abilities", "activated", ANY_SEGMENT], 1),
];
const VALUE_MARK: &str = "=";
const TRUE_VALUE: &str = "=true";
/// A path is hashed whole and as its last two segments, so the same effect
/// under a spell and under an ability shares buckets. A path inside an
/// indexed array is also hashed as `#<position>|` and those two segments, so
/// "ability 2 deals damage" shares buckets across cards.
const SUFFIX_SEGMENTS: usize = 2;
const INDEX_SUFFIX_MARK: &str = "|";
const PATH_KIND: &str = "path";
const AMOUNT_KIND: &str = "amount";
const HASH_SEPARATOR: u8 = 0;
const HASH_PREFIX_BYTES: usize = 8;

const GENERIC_SYMBOL: &str = "Generic";
const COLORED_SYMBOL: &str = "Colored";
const COLORED_MANA_VALUE: i64 = 1;

/// CR 105.1: the color names `Color` serializes to, with the color and pip
/// columns of each.
const COLORS: [(&str, usize, usize); 5] = [
    ("White", card_feature::COLOR_WHITE, card_feature::PIP_WHITE),
    ("Blue", card_feature::COLOR_BLUE, card_feature::PIP_BLUE),
    ("Black", card_feature::COLOR_BLACK, card_feature::PIP_BLACK),
    ("Red", card_feature::COLOR_RED, card_feature::PIP_RED),
    ("Green", card_feature::COLOR_GREEN, card_feature::PIP_GREEN),
];

/// CR 107.4 and 202.3: each mana symbol other than colored and generic
/// mana, with its column and what it adds to the mana value.
const SYMBOLS: [(&str, usize, i64); 8] = [
    ("Colorless", card_feature::PIP_COLORLESS, 1),
    ("Snow", card_feature::PIP_SNOW, 1),
    ("X", card_feature::X, 0),
    ("Hybrid", card_feature::PIP_HYBRID, 1),
    ("MonocoloredHybrid", card_feature::PIP_HYBRID, 2),
    ("ColorlessHybrid", card_feature::PIP_HYBRID, 1),
    ("Phyrexian", card_feature::PIP_PHYREXIAN, 1),
    ("HybridPhyrexian", card_feature::PIP_PHYREXIAN, 1),
];

/// CR 205.2 card types.
const CARD_TYPES: [(&str, usize); 9] = [
    ("Artifact", card_feature::TYPE_ARTIFACT),
    ("Battle", card_feature::TYPE_BATTLE),
    ("Creature", card_feature::TYPE_CREATURE),
    ("Enchantment", card_feature::TYPE_ENCHANTMENT),
    ("Instant", card_feature::TYPE_INSTANT),
    ("Land", card_feature::TYPE_LAND),
    ("Planeswalker", card_feature::TYPE_PLANESWALKER),
    ("Sorcery", card_feature::TYPE_SORCERY),
    ("Tribal", card_feature::TYPE_TRIBAL),
];

/// CR 205.4 supertypes.
const SUPERTYPES: [(&str, usize); 4] = [
    ("Basic", card_feature::SUPERTYPE_BASIC),
    ("Legendary", card_feature::SUPERTYPE_LEGENDARY),
    ("Snow", card_feature::SUPERTYPE_SNOW),
    ("World", card_feature::SUPERTYPE_WORLD),
];

/// CR 305.6: the basic land types, each of which gives a land an intrinsic
/// mana ability the card definition does not list.
const BASIC_LAND_TYPES: [(&str, usize); 5] = [
    ("Plains", card_feature::LAND_PLAINS),
    ("Island", card_feature::LAND_ISLAND),
    ("Swamp", card_feature::LAND_SWAMP),
    ("Mountain", card_feature::LAND_MOUNTAIN),
    ("Forest", card_feature::LAND_FOREST),
];

/// The printed numbers, each with the column that says it is printed.
const STATS: [(&str, usize, usize); 4] = [
    ("power", card_feature::HAS_POWER, card_feature::POWER),
    (
        "toughness",
        card_feature::HAS_TOUGHNESS,
        card_feature::TOUGHNESS,
    ),
    ("loyalty", card_feature::HAS_LOYALTY, card_feature::LOYALTY),
    ("defense", card_feature::HAS_DEFENSE, card_feature::DEFENSE),
];

/// What one card table row describes.
#[derive(Debug, Clone, Copy)]
pub enum FeatureSource<'a> {
    Pad,
    /// The `<unknown>` row, a card the observing seat cannot name.
    UnknownCard,
    /// A serialized `CardDefinition`.
    Card(&'a Value),
    /// The serialized `CardDefinition` of a token.
    Token(&'a Value),
    /// A `creature_type:` row, by the type's name.
    CreatureType(&'a str),
}

/// What a `mode` or `activate_ability` candidate picks out of its card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartKind {
    /// One option of `casting/modes`.
    Mode,
    /// One activated ability, as the engine lists them for the source's zone.
    Ability,
}

/// The root segment of each part kind's walk.
const PART_ROOTS: [(PartKind, &str); 2] =
    [(PartKind::Mode, "mode"), (PartKind::Ability, "ability")];

impl PartKind {
    pub fn root(self) -> &'static str {
        PART_ROOTS
            .iter()
            .find(|(kind, _)| *kind == self)
            .map(|(_, root)| *root)
            .expect("PART_ROOTS lists every part kind")
    }
}

/// The key of a serialized mode or activated ability in `card_parts.csv`:
/// the hex SHA-256 of the kind's root and the part's `semantic` JSON, so two
/// cards with the same ability share one row.
pub fn part_key(kind: PartKind, part: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(kind.root().as_bytes());
    hasher.update([HASH_SEPARATOR]);
    hasher.update(semantic(part).to_string().as_bytes());
    hex(&hasher.finalize())
}

/// One row of `card_features.csv`. The values are raw counts and amounts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CardFeatures([i64; F_CARD]);

impl CardFeatures {
    pub fn values(&self) -> &[i64; F_CARD] {
        &self.0
    }

    /// The vector of one row.
    pub fn of(source: FeatureSource<'_>) -> Self {
        let mut walk = Walk::default();
        match source {
            FeatureSource::Pad => {}
            FeatureSource::UnknownCard => walk.add(card_feature::UNKNOWN_CARD, 1),
            FeatureSource::Card(card) => walk.card(&semantic(card)),
            FeatureSource::Token(token) => {
                walk.add(card_feature::TOKEN_ROW, 1);
                walk.card(&semantic(token));
            }
            FeatureSource::CreatureType(name) => {
                walk.add(card_feature::CREATURE_TYPE_ROW, 1);
                walk.presence(&[SUBTYPES_KEY.to_owned(), format!("{VALUE_MARK}{name}")]);
            }
        }
        Self(walk.values)
    }
}

impl CardFeatures {
    /// The vector of one mode or activated ability: the walk of its
    /// `semantic` value from a root that names only the part's kind, so the
    /// vector says what the part does and not which card has it.
    pub fn of_part(kind: PartKind, part: &Value) -> Self {
        let mut walk = Walk::default();
        let mut path = vec![kind.root().to_owned()];
        walk.node(&mut path, &semantic(part));
        Self(walk.values)
    }

    /// The vector of `values`, for a table read from its CSV text.
    pub(crate) fn from_values(values: [i64; F_CARD]) -> Self {
        Self(values)
    }
}

/// The bucket a hashed path lands in for one of its hashes.
pub fn bucket(kind: &str, path: &str, hash: usize, buckets: usize) -> usize {
    let mut hasher = Sha256::new();
    hasher.update(card_feature::HASH_DOMAIN.as_bytes());
    hasher.update([HASH_SEPARATOR]);
    hasher.update(kind.as_bytes());
    hasher.update([HASH_SEPARATOR]);
    hasher.update(hash.to_le_bytes());
    hasher.update([HASH_SEPARATOR]);
    hasher.update(path.as_bytes());
    let digest = hasher.finalize();
    let prefix: [u8; HASH_PREFIX_BYTES] = digest[..HASH_PREFIX_BYTES]
        .try_into()
        .expect("a SHA-256 digest is longer than 8 bytes");
    let buckets = u64::try_from(buckets).expect("a bucket count fits a u64");
    usize::try_from(u64::from_be_bytes(prefix) % buckets).expect("a bucket fits a usize")
}

/// The paths a serialized card emits, whole and as suffixes. The collision
/// audit reads them to report which paths share buckets.
pub fn paths(card: &Value) -> Vec<String> {
    let mut walk = Walk {
        record: true,
        ..Walk::default()
    };
    walk.card(&semantic(card));
    walk.recorded
}

/// The amount paths a serialized card emits. The collision audit reads them.
pub fn amount_paths(card: &Value) -> Vec<String> {
    let mut walk = Walk {
        record: true,
        ..Walk::default()
    };
    walk.card(&semantic(card));
    walk.recorded_amounts
}

fn is_display_text(key: &str, parent: Option<&str>) -> bool {
    TEXT_KEYS.contains(&key)
        || (key == NAME_KEY
            && !parent.is_some_and(|parent| NAME_SELECTING_PARENTS.contains(&parent)))
}

fn is_namespace(key: &str, parent: Option<&str>) -> bool {
    key == EXTENDED_KEY || modules::is_module(key, parent)
}

/// What a serialized card does: the card with every display text key
/// removed and every namespace layer lifted into its parent, so
/// `{"Extended": {"Reanimator": {"ReturnTapped": ..}}}` becomes
/// `{"ReturnTapped": ..}` and `{"Rule": {"Ponza": "UncastCreaturesAreExiled"}}`
/// becomes `{"Rule": "UncastCreaturesAreExiled"}`. Two cards that play the same give equal values,
/// and the feature walk reads only this value.
pub fn semantic(card: &Value) -> Value {
    semantic_node(card, None)
}

fn semantic_node(value: &Value, parent: Option<&str>) -> Value {
    match value {
        Value::Object(fields) => {
            // An enum value that is only a namespace becomes what it wraps,
            // including a unit variant: `{"Extended": "OtherThanSource"}` is
            // `"OtherThanSource"`.
            if let Some((key, inner)) = fields.iter().next().filter(|_| fields.len() == 1) {
                if is_namespace(key, parent) {
                    return semantic_node(inner, Some(key));
                }
            }
            let mut out = Map::new();
            semantic_fields(fields, parent, &mut out);
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| semantic_node(item, parent))
                .collect(),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

fn semantic_fields(
    fields: &Map<String, Value>,
    parent: Option<&str>,
    out: &mut Map<String, Value>,
) {
    for (key, value) in fields {
        if is_display_text(key, parent) {
            continue;
        }
        if is_namespace(key, parent) {
            if let Some(inner) = value.as_object() {
                let mut lifted = Map::new();
                semantic_fields(inner, Some(key), &mut lifted);
                // A lifted key that the parent already holds stays under the
                // namespace, so no value is lost.
                if lifted
                    .keys()
                    .all(|lifted| !out.contains_key(lifted) && !fields.contains_key(lifted))
                {
                    out.extend(lifted);
                    continue;
                }
            }
        }
        out.insert(key.clone(), semantic_node(value, Some(key)));
    }
}

#[derive(Debug)]
struct Walk {
    values: [i64; F_CARD],
    record: bool,
    recorded: Vec<String>,
    recorded_amounts: Vec<String>,
}

impl Default for Walk {
    fn default() -> Self {
        Self {
            values: [0; F_CARD],
            record: false,
            recorded: Vec::new(),
            recorded_amounts: Vec::new(),
        }
    }
}

fn number(value: &Number) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|value| i64::try_from(value).ok()))
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::Array(items) => items.is_empty(),
        Value::String(text) => text.is_empty(),
        Value::Number(value) => number(value) == Some(0),
        Value::Bool(true) | Value::Object(_) => false,
    }
}

/// The number of the first position when `path` holds an indexed array.
fn first_index(path: &[String]) -> Option<usize> {
    INDEXED_ARRAYS.iter().find_map(|(end, first)| {
        let matches = path.len() >= end.len()
            && path[path.len() - end.len()..]
                .iter()
                .zip(end.iter())
                .all(|(segment, pattern)| *pattern == ANY_SEGMENT || segment == pattern);
        matches.then_some(*first)
    })
}

fn strings(value: Option<&Value>) -> impl Iterator<Item = &str> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

impl Walk {
    fn add(&mut self, column: usize, amount: i64) {
        self.values[column] += amount;
    }

    fn hashed(&mut self, kind: &str, start: usize, width: usize, path: &str, amount: i64) {
        for hash in 0..card_feature::HASHES_PER_PATH {
            let column = start + bucket(kind, path, hash, width);
            self.add(column, amount);
        }
    }

    fn presence(&mut self, segments: &[String]) {
        let whole = segments.join(PATH_SEPARATOR);
        let mut emitted = vec![whole];
        if segments.len() > SUFFIX_SEGMENTS {
            let tail_start = segments.len() - SUFFIX_SEGMENTS;
            let tail = segments[tail_start..].join(PATH_SEPARATOR);
            let index = segments[..tail_start]
                .iter()
                .rev()
                .find(|segment| segment.starts_with(INDEX_MARK));
            if let Some(index) = index {
                emitted.push(format!("{index}{INDEX_SUFFIX_MARK}{tail}"));
            }
            emitted.push(tail);
        }
        for path in emitted {
            self.hashed(
                PATH_KIND,
                card_feature::PATH,
                card_feature::PATH_WIDTH,
                &path,
                1,
            );
            if self.record {
                self.recorded.push(path);
            }
        }
    }

    fn amount(&mut self, segments: &[String], amount: i64) {
        let path = segments.join(PATH_SEPARATOR);
        self.hashed(
            AMOUNT_KIND,
            card_feature::AMOUNT,
            card_feature::AMOUNT_WIDTH,
            &path,
            amount,
        );
        if self.record {
            self.recorded_amounts.push(path);
        }
    }

    fn card(&mut self, card: &Value) {
        self.fixed(card);
        let mut path = Vec::new();
        self.card_fields(&mut path, card);
    }

    /// The root fields of a card or of its back face.
    fn card_fields(&mut self, path: &mut Vec<String>, card: &Value) {
        let Some(fields) = card.as_object() else {
            self.add(card_feature::UNRECOGNIZED, 1);
            return;
        };
        for (key, value) in fields {
            if is_empty(value) {
                continue;
            }
            path.push(key.clone());
            if key == BACK_FACE_KEY {
                self.presence(path);
                self.card_fields(path, value);
            } else {
                self.node(path, value);
            }
            path.pop();
        }
    }

    fn object(&mut self, path: &mut Vec<String>, fields: &Map<String, Value>) {
        for (key, value) in fields {
            if is_empty(value) {
                continue;
            }
            path.push(key.clone());
            self.node(path, value);
            path.pop();
        }
    }

    fn node(&mut self, path: &mut Vec<String>, value: &Value) {
        match value {
            Value::Null | Value::Bool(false) => {}
            Value::Bool(true) => {
                path.push(TRUE_VALUE.to_owned());
                self.presence(path);
                path.pop();
            }
            Value::Number(value) => match number(value) {
                Some(0) => {}
                Some(amount) => {
                    self.presence(path);
                    self.amount(path, amount);
                }
                None => self.add(card_feature::UNRECOGNIZED, 1),
            },
            Value::String(text) => {
                if !text.is_empty() {
                    path.push(format!("{VALUE_MARK}{text}"));
                    self.presence(path);
                    path.pop();
                }
            }
            Value::Array(items) => match first_index(path) {
                Some(first) => {
                    for (position, item) in items.iter().enumerate() {
                        path.push(format!("{INDEX_MARK}{}", first + position));
                        self.node(path, item);
                        path.pop();
                    }
                }
                None => items.iter().for_each(|item| self.node(path, item)),
            },
            Value::Object(fields) => {
                self.presence(path);
                self.object(path, fields);
            }
        }
    }

    /// The named columns: mana cost, colors, types and printed numbers.
    fn fixed(&mut self, card: &Value) {
        let symbols = card
            .get(MANA_COST_KEY)
            .and_then(|cost| cost.get(SYMBOLS_KEY))
            .and_then(Value::as_array);
        for symbol in symbols.into_iter().flatten() {
            self.symbol(symbol);
        }
        for color in strings(card.get(COLORS_KEY)) {
            match COLORS.iter().find(|(name, _, _)| *name == color) {
                Some((_, column, _)) => self.add(*column, 1),
                None => self.add(card_feature::UNRECOGNIZED, 1),
            }
        }
        for (key, table) in [
            (CARD_TYPES_KEY, CARD_TYPES.as_slice()),
            (SUPERTYPES_KEY, SUPERTYPES.as_slice()),
        ] {
            for name in strings(card.get(key)) {
                match table.iter().find(|(known, _)| *known == name) {
                    Some((_, column)) => self.add(*column, 1),
                    None => self.add(card_feature::UNRECOGNIZED, 1),
                }
            }
        }
        for subtype in strings(card.get(SUBTYPES_KEY)) {
            if let Some((_, column)) = BASIC_LAND_TYPES.iter().find(|(name, _)| *name == subtype) {
                self.add(*column, 1);
            }
        }
        for (key, has, column) in STATS {
            match card.get(key) {
                None | Some(Value::Null) => {}
                Some(Value::Number(value)) => {
                    self.add(has, 1);
                    match number(value) {
                        Some(amount) => self.add(column, amount),
                        None => self.add(card_feature::UNRECOGNIZED, 1),
                    }
                }
                Some(_) => self.add(card_feature::UNRECOGNIZED, 1),
            }
        }
        if card.get(MODAL_KEY).and_then(Value::as_bool) == Some(true) {
            self.add(card_feature::MODAL, 1);
        }
        if card.get(BACK_FACE_KEY).is_some_and(|face| !face.is_null()) {
            self.add(card_feature::BACK_FACE, 1);
        }
    }

    fn symbol(&mut self, symbol: &Value) {
        let (kind, payload) = match symbol {
            Value::String(kind) => (kind.as_str(), None),
            Value::Object(fields) if fields.len() == 1 => {
                let (kind, payload) = fields.iter().next().expect("one field");
                (kind.as_str(), Some(payload))
            }
            _ => {
                self.add(card_feature::UNRECOGNIZED, 1);
                return;
            }
        };
        if kind == GENERIC_SYMBOL {
            match payload.and_then(Value::as_number).and_then(number) {
                Some(amount) => {
                    self.add(card_feature::GENERIC, amount);
                    self.add(card_feature::MANA_VALUE, amount);
                }
                None => self.add(card_feature::UNRECOGNIZED, 1),
            }
            return;
        }
        if kind == COLORED_SYMBOL {
            let color = payload.and_then(Value::as_str);
            match COLORS.iter().find(|(name, _, _)| Some(*name) == color) {
                Some((_, _, pip)) => {
                    self.add(*pip, 1);
                    self.add(card_feature::MANA_VALUE, COLORED_MANA_VALUE);
                }
                None => self.add(card_feature::UNRECOGNIZED, 1),
            }
            return;
        }
        match SYMBOLS.iter().find(|(name, _, _)| *name == kind) {
            Some((_, column, mana_value)) => {
                self.add(*column, 1);
                self.add(card_feature::MANA_VALUE, *mana_value);
            }
            None => self.add(card_feature::UNRECOGNIZED, 1),
        }
    }
}

/// The CSV header: `id`, then one name per column.
pub fn header() -> String {
    let names = card_feature::FIXED_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .chain(
            (0..card_feature::RESERVED_FIXED_WIDTH).map(|i| format!("{RESERVED_FIXED_PREFIX}{i}")),
        )
        .chain((0..card_feature::PATH_WIDTH).map(|i| format!("{PATH_PREFIX}{i}")))
        .chain((0..card_feature::AMOUNT_WIDTH).map(|i| format!("{AMOUNT_PREFIX}{i}")));
    let mut line = ID_COLUMN.to_owned();
    for name in names {
        line.push(FIELD_SEPARATOR);
        line.push_str(&name);
    }
    line
}

/// The whole table, one row per card id from 0.
pub fn render(rows: &[CardFeatures]) -> String {
    let mut text = header();
    text.push(LINE_END);
    for (id, row) in rows.iter().enumerate() {
        text.push_str(&id.to_string());
        for value in row.values() {
            text.push(FIELD_SEPARATOR);
            text.push_str(&value.to_string());
        }
        text.push(LINE_END);
    }
    text
}

/// `card_features.lock`: the table's row count and SHA-256, and the
/// `features_version` the rows were computed for. Within one features
/// version the table only grows at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureLock {
    pub lock: Lock,
    pub features_version: u32,
}

impl FeatureLock {
    pub fn parse(text: &str) -> Result<Self, ContractError> {
        let features_version = text
            .lines()
            .filter_map(|line| line.split_once(' '))
            .find(|(key, _)| *key == LOCK_FEATURES_VERSION_KEY)
            .and_then(|(_, value)| value.parse().ok())
            .ok_or(ContractError::LockField(LOCK_FEATURES_VERSION_KEY))?;
        Ok(Self {
            lock: Lock::parse(text)?,
            features_version,
        })
    }

    pub fn render(&self) -> String {
        format!(
            "{}{LOCK_FEATURES_VERSION_KEY} {}{LINE_END}",
            self.lock.render(),
            self.features_version
        )
    }
}

/// The lock file of a table rendered for this crate's `features_version`.
pub fn render_lock(text: &str, rows: usize) -> String {
    FeatureLock {
        lock: Lock {
            rows,
            sha256: sha256_hex(text.as_bytes()),
        },
        features_version: FEATURES_VERSION,
    }
    .render()
}

/// `card_features.csv`, checked against its lock and the schema's layout.
#[derive(Debug, Clone)]
pub struct FeatureTable {
    text: PrefixHashes,
    rows: Vec<CardFeatures>,
}

impl FeatureTable {
    pub const FILE: &'static str = "card_features.csv";

    pub fn parse(csv_text: &str, lock_text: &str) -> Result<Self, ContractError> {
        let FeatureLock {
            lock,
            features_version,
        } = FeatureLock::parse(lock_text)?;
        if features_version != FEATURES_VERSION {
            return Err(ContractError::FeatureTableVersion {
                table: features_version,
                contract: FEATURES_VERSION,
            });
        }
        let bad = |message: String| ContractError::Csv {
            file: Self::FILE,
            message,
        };
        let mut lines = csv_text.lines();
        if lines.next() != Some(header().as_str()) {
            return Err(bad("the header does not match schema.json".to_owned()));
        }
        let mut rows = Vec::new();
        for (position, line) in lines.enumerate() {
            let mut fields = line.split(FIELD_SEPARATOR);
            let id: Option<usize> = fields.next().and_then(|id| id.parse().ok());
            if id != Some(position) {
                return Err(bad(format!("row {position} does not start with its id")));
            }
            let values: Vec<i64> = fields
                .map(|value| value.parse())
                .collect::<Result<_, _>>()
                .map_err(|_| bad(format!("row {position} has a value that is not an integer")))?;
            let values: [i64; F_CARD] = values
                .try_into()
                .map_err(|_| bad(format!("row {position} does not have F_CARD values")))?;
            rows.push(CardFeatures(values));
        }
        if rows.len() != lock.rows || sha256_hex(csv_text.as_bytes()) != lock.sha256 {
            return Err(ContractError::LockMismatch { file: Self::FILE });
        }
        Ok(Self {
            text: PrefixHashes::new(csv_text, lock.rows, &lock.sha256),
            rows,
        })
    }

    pub fn rows(&self) -> &[CardFeatures] {
        &self.rows
    }

    /// The table compiled into this crate.
    pub fn embedded() -> Result<Self, ContractError> {
        Self::parse(FEATURES_CSV, FEATURES_LOCK)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn row(&self, card: CardId) -> Option<&CardFeatures> {
        self.rows.get(usize::try_from(card.0).ok()?)
    }

    pub fn text(&self) -> &str {
        self.text.text()
    }

    pub fn prefix_stamp(&self, rows: usize) -> Result<TableStamp, ContractError> {
        if rows > self.rows.len() {
            return Err(ContractError::NewerTable {
                file: Self::FILE,
                rows,
                local: self.rows.len(),
            });
        }
        Ok(TableStamp {
            rows,
            sha256: self.text.sha256(rows),
        })
    }

    pub fn stamp(&self) -> TableStamp {
        self.prefix_stamp(self.rows.len())
            .expect("a table's full prefix exists")
    }

    /// Accepts a stamp from a table that is this table or a prefix of it.
    pub fn check(&self, remote: &TableStamp) -> Result<(), ContractError> {
        if self.prefix_stamp(remote.rows)? == *remote {
            Ok(())
        } else {
            Err(ContractError::TableMismatch { file: Self::FILE })
        }
    }
}
