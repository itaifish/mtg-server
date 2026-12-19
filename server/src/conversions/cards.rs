use mtg_server_sdk::model as api;
use mtg_server_sdk::output::ListImplementedCardsOutput;
use serde_json::Value;
use tokio_postgres::Row;

use mtg_engine::cards::{all_card_names, card_by_name};
use mtg_engine::game::card::CardDefinition;

const DEFAULT_PAGE_SIZE: usize = 100;
const MAX_PAGE_SIZE: usize = 250;
const WORD_SEPARATOR: &str = " ";
const TYPE_SEPARATOR: &str = " — ";
const ZERO_COST: &str = "{0}";

/// One row of the `cards` table, which the seed binary fills from Scryfall's
/// oracle_cards bulk data. The full Scryfall object stays in `scryfall_json`
/// so the faces of a split or double-faced card are available.
pub struct CardRecord {
    pub name: String,
    pub oracle_id: String,
    pub type_line: Option<String>,
    pub mana_cost: Option<String>,
    pub oracle_text: Option<String>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub loyalty: Option<String>,
    pub colors: Option<Value>,
    pub scryfall_json: Value,
}

impl CardRecord {
    pub fn from_row(row: &Row) -> Result<Self, tokio_postgres::Error> {
        let oracle_id: Option<String> = row.try_get("oracle_id")?;
        Ok(Self {
            name: row.try_get("name")?,
            oracle_id: oracle_id.unwrap_or_default(),
            type_line: row.try_get("type_line")?,
            mana_cost: row.try_get("mana_cost")?,
            oracle_text: row.try_get("oracle_text")?,
            power: row.try_get("power")?,
            toughness: row.try_get("toughness")?,
            loyalty: row.try_get("loyalty")?,
            colors: row.try_get("colors")?,
            scryfall_json: row.try_get("scryfall_json")?,
        })
    }
}

fn string_field(value: &Value, field: &str) -> Option<String> {
    value.get(field).and_then(Value::as_str).map(String::from)
}

fn api_color(letter: &str) -> Option<api::CardColor> {
    match letter {
        "W" => Some(api::CardColor::White),
        "U" => Some(api::CardColor::Blue),
        "B" => Some(api::CardColor::Black),
        "R" => Some(api::CardColor::Red),
        "G" => Some(api::CardColor::Green),
        _ => None,
    }
}

fn colors_field(value: Option<&Value>) -> Vec<api::CardColor> {
    value
        .and_then(Value::as_array)
        .map(|colors| {
            colors
                .iter()
                .filter_map(Value::as_str)
                .filter_map(api_color)
                .collect()
        })
        .unwrap_or_default()
}

fn face_from_json(
    value: &Value,
    record: &CardRecord,
    fallback_colors: &[api::CardColor],
) -> api::CardFace {
    let colors = match value.get("colors") {
        Some(_) => colors_field(value.get("colors")),
        None => fallback_colors.to_vec(),
    };
    api::CardFace {
        name: string_field(value, "name").unwrap_or_else(|| record.name.clone()),
        type_line: string_field(value, "type_line")
            .or_else(|| record.type_line.clone())
            .unwrap_or_default(),
        oracle_text: string_field(value, "oracle_text")
            .or_else(|| record.oracle_text.clone())
            .unwrap_or_default(),
        mana_cost: string_field(value, "mana_cost")
            .or_else(|| record.mana_cost.clone())
            .unwrap_or_default(),
        colors,
        power: string_field(value, "power").or_else(|| record.power.clone()),
        toughness: string_field(value, "toughness").or_else(|| record.toughness.clone()),
        loyalty: string_field(value, "loyalty").or_else(|| record.loyalty.clone()),
    }
}

fn single_face(record: &CardRecord) -> api::CardFace {
    api::CardFace {
        name: record.name.clone(),
        type_line: record.type_line.clone().unwrap_or_default(),
        oracle_text: record.oracle_text.clone().unwrap_or_default(),
        mana_cost: record.mana_cost.clone().unwrap_or_default(),
        colors: colors_field(record.colors.as_ref()),
        power: record.power.clone(),
        toughness: record.toughness.clone(),
        loyalty: record.loyalty.clone(),
    }
}

/// CR 712: Scryfall puts the faces of a split or double-faced card in
/// `card_faces`, front face first.
fn card_faces(record: &CardRecord) -> Vec<api::CardFace> {
    let Some(faces) = record
        .scryfall_json
        .get("card_faces")
        .and_then(Value::as_array)
        .filter(|faces| !faces.is_empty())
    else {
        return vec![single_face(record)];
    };
    let fallback_colors = colors_field(record.colors.as_ref());
    faces
        .iter()
        .map(|face| face_from_json(face, record, &fallback_colors))
        .collect()
}

pub fn card_data(record: &CardRecord, image_url: String) -> api::CardData {
    let faces = card_faces(record);
    let front = faces
        .first()
        .cloned()
        .unwrap_or_else(|| single_face(record));
    api::CardData {
        name: front.name,
        oracle_id: record.oracle_id.clone(),
        type_line: front.type_line,
        oracle_text: front.oracle_text,
        mana_cost: front.mana_cost,
        colors: front.colors,
        power: front.power,
        toughness: front.toughness,
        loyalty: front.loyalty,
        image_url,
        faces,
    }
}

/// CR 205.1a: supertypes, card types, then a dash and the subtypes.
fn type_line(card: &CardDefinition) -> String {
    let types: Vec<String> = card
        .supertypes
        .iter()
        .map(|supertype| format!("{supertype:?}"))
        .chain(
            card.card_types
                .iter()
                .map(|card_type| format!("{card_type:?}")),
        )
        .collect();
    let types = types.join(WORD_SEPARATOR);
    if card.subtypes.is_empty() {
        types
    } else {
        format!(
            "{types}{TYPE_SEPARATOR}{}",
            card.subtypes.join(WORD_SEPARATOR)
        )
    }
}

fn summary_mana_cost(card: &CardDefinition) -> String {
    match &card.mana_cost {
        None => String::new(),
        Some(cost) if cost.symbols.is_empty() => ZERO_COST.into(),
        Some(cost) => cost.to_string(),
    }
}

fn card_summary(card: &CardDefinition) -> String {
    let mut parts = Vec::new();
    let cost = summary_mana_cost(card);
    if !cost.is_empty() {
        parts.push(cost);
    }
    parts.push(type_line(card));
    if let (Some(power), Some(toughness)) = (card.power, card.toughness) {
        parts.push(format!("{power}/{toughness}"));
    } else if let Some(loyalty) = card.loyalty {
        parts.push(format!("Loyalty {loyalty}"));
    }
    parts.join(WORD_SEPARATOR)
}

/// One page of the sorted registry. `limit` and `offset` are the raw query
/// values, so out-of-range input is clamped here rather than trusted.
pub fn implemented_cards_page(
    limit: Option<i32>,
    offset: Option<i32>,
) -> ListImplementedCardsOutput {
    let mut names = all_card_names();
    names.sort_unstable();
    let limit = limit
        .map(|value| value.max(1) as usize)
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .min(MAX_PAGE_SIZE);
    let offset = offset.unwrap_or(0).max(0) as usize;
    let cards = names
        .iter()
        .skip(offset)
        .take(limit)
        .filter_map(|name| card_by_name(name))
        .map(|card| api::ImplementedCard {
            name: card.name.clone(),
            summary: card_summary(card),
        })
        .collect();
    let next_offset = (offset + limit < names.len()).then_some((offset + limit) as i32);
    ListImplementedCardsOutput {
        cards,
        total_count: names.len() as i32,
        next_offset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn record(scryfall_json: Value) -> CardRecord {
        CardRecord {
            name: "Lightning Bolt".into(),
            oracle_id: "bolt-oracle".into(),
            type_line: Some("Instant".into()),
            mana_cost: Some("{R}".into()),
            oracle_text: Some("Lightning Bolt deals 3 damage to any target.".into()),
            power: None,
            toughness: None,
            loyalty: None,
            colors: Some(json!(["R"])),
            scryfall_json,
        }
    }

    #[test]
    fn single_faced_card_uses_the_row_columns() {
        let data = card_data(&record(json!({})), "https://example.test/bolt.jpg".into());

        assert_eq!(data.name, "Lightning Bolt");
        assert_eq!(data.type_line, "Instant");
        assert_eq!(data.mana_cost, "{R}");
        assert_eq!(data.colors, vec![api::CardColor::Red]);
        assert!(data.oracle_text.contains("deals 3 damage"));
        assert_eq!(data.faces.len(), 1);
        assert_eq!(data.image_url, "https://example.test/bolt.jpg");
    }

    #[test]
    fn split_card_returns_both_faces_with_their_costs() {
        let mut record = record(json!({
            "card_faces": [
                {
                    "name": "Wear",
                    "mana_cost": "{1}{R}",
                    "type_line": "Instant",
                    "oracle_text": "Destroy target artifact."
                },
                {
                    "name": "Tear",
                    "mana_cost": "{W}",
                    "type_line": "Instant",
                    "oracle_text": "Destroy target enchantment."
                }
            ]
        }));
        record.name = "Wear // Tear".into();
        record.mana_cost = Some("{1}{R} // {W}".into());
        record.type_line = Some("Instant // Instant".into());

        let data = card_data(&record, "https://example.test/wear.jpg".into());

        assert_eq!(data.name, "Wear");
        assert_eq!(data.mana_cost, "{1}{R}");
        assert_eq!(data.faces.len(), 2);
        assert_eq!(data.faces[1].name, "Tear");
        assert_eq!(data.faces[1].mana_cost, "{W}");
        assert_eq!(data.faces[1].oracle_text, "Destroy target enchantment.");
        assert_eq!(data.colors, vec![api::CardColor::Red]);
        assert_eq!(data.faces[1].colors, vec![api::CardColor::Red]);
    }

    #[test]
    fn double_faced_card_returns_both_faces_front_first() {
        let mut record = record(json!({
            "card_faces": [
                {
                    "name": "Ajani, Nacatl Pariah",
                    "mana_cost": "{1}{W}",
                    "type_line": "Legendary Creature — Cat Warrior",
                    "oracle_text": "When Ajani enters, create a 1/1 white Cat Warrior creature token.",
                    "colors": ["W"],
                    "power": "1",
                    "toughness": "2"
                },
                {
                    "name": "Ajani, Nacatl Avenger",
                    "mana_cost": "",
                    "type_line": "Legendary Planeswalker — Ajani",
                    "oracle_text": "+1: Put a +1/+1 counter on target creature.",
                    "colors": ["R", "W"],
                    "loyalty": "3"
                }
            ]
        }));
        record.name = "Ajani, Nacatl Pariah // Ajani, Nacatl Avenger".into();
        record.mana_cost = None;
        record.type_line =
            Some("Legendary Creature — Cat Warrior // Legendary Planeswalker — Ajani".into());

        let data = card_data(&record, "https://example.test/ajani.jpg".into());

        let names: Vec<&str> = data.faces.iter().map(|face| face.name.as_str()).collect();
        assert_eq!(names, ["Ajani, Nacatl Pariah", "Ajani, Nacatl Avenger"]);
        assert_eq!(data.name, "Ajani, Nacatl Pariah");
        assert_eq!(data.mana_cost, "{1}{W}");
        assert_eq!(data.faces[0].power.as_deref(), Some("1"));
        assert_eq!(data.faces[1].loyalty.as_deref(), Some("3"));
        assert_eq!(
            data.faces[1].colors,
            vec![api::CardColor::Red, api::CardColor::White]
        );
    }

    #[test]
    fn modal_double_faced_card_returns_the_land_back() {
        let mut record = record(json!({
            "card_faces": [
                {
                    "name": "Sink into Stupor",
                    "mana_cost": "{1}{U}{U}",
                    "type_line": "Instant",
                    "oracle_text": "Return target spell or nonland permanent an opponent controls to its owner's hand.",
                    "colors": ["U"]
                },
                {
                    "name": "Soporific Springs",
                    "mana_cost": "",
                    "type_line": "Land",
                    "oracle_text": "As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                    "colors": []
                }
            ]
        }));
        record.name = "Sink into Stupor // Soporific Springs".into();

        let data = card_data(&record, "https://example.test/sink.jpg".into());

        assert_eq!(data.faces.len(), 2);
        assert_eq!(data.faces[1].name, "Soporific Springs");
        assert_eq!(data.faces[1].type_line, "Land");
        assert!(data.faces[1].oracle_text.contains("pay 3 life"));
        assert!(data.faces[1].colors.is_empty());
    }

    #[test]
    fn creature_summary_carries_cost_types_and_power() {
        let page = implemented_cards_page(Some(250), Some(0));
        let bears = page
            .cards
            .iter()
            .find(|entry| entry.name == "Grizzly Bears")
            .expect("Grizzly Bears is registered");

        assert_eq!(bears.summary, "{1}{G} Creature — Bear 2/2");
    }

    #[test]
    fn pages_cover_the_sorted_registry_without_overlap() {
        let mut pages = vec![implemented_cards_page(Some(250), Some(0))];
        while let Some(offset) = pages.last().and_then(|page| page.next_offset) {
            pages.push(implemented_cards_page(Some(250), Some(offset)));
        }
        let names: Vec<&str> = pages
            .iter()
            .flat_map(|page| page.cards.iter().map(|entry| entry.name.as_str()))
            .collect();
        assert_eq!(pages[0].total_count, names.len() as i32);
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted);

        let first = implemented_cards_page(Some(10), Some(0));
        let second = implemented_cards_page(Some(10), Some(10));
        assert_eq!(first.next_offset, Some(10));
        assert_eq!(second.next_offset, Some(20));
        assert_eq!(first.cards.len(), 10);
        assert_ne!(
            first.cards.last().unwrap().name,
            second.cards.first().unwrap().name
        );
    }

    #[test]
    fn out_of_range_page_values_are_clamped() {
        let page = implemented_cards_page(Some(0), Some(-5));

        assert!(!page.cards.is_empty());
        assert_eq!(page.next_offset, Some(1));
    }
}
