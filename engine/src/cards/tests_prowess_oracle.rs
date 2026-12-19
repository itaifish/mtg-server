use super::card_by_name;
use crate::game::card::CardDefinition;
use crate::game::mana::Color;

/// Scryfall prints {0} for a mana cost with no symbols.
const ZERO_COST: &str = "{0}";
const TYPE_SEPARATOR: &str = " — ";
const WORD_SEPARATOR: &str = " ";

/// The Scryfall oracle text of a card, fetched on 2026-12-16 from POST
/// /cards/collection.
struct OracleCard {
    name: &'static str,
    mana_cost: &'static str,
    colors: &'static [Color],
    type_line: &'static str,
    text: &'static str,
}

const PROWESS_ORACLE: [OracleCard; 25] = [
    OracleCard {
        name: "Arid Mesa",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for a Mountain or Plains card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Bloodstained Mire",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for a Swamp or Mountain card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Consign to Memory",
        mana_cost: "{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Replicate {1} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\nCounter target triggered ability or colorless spell.",
    },
    OracleCard {
        name: "Cori-Steel Cutter",
        mana_cost: "{1}{R}",
        colors: &[Color::Red],
        type_line: "Artifact — Equipment",
        text: "Equipped creature gets +1/+1 and has trample and haste.\nFlurry — Whenever you cast your second spell each turn, create a 1/1 white Monk creature token with prowess. You may attach this Equipment to it. (Whenever you cast a noncreature spell, the token gets +1/+1 until end of turn.)\nEquip {1}{R}",
    },
    OracleCard {
        name: "Dragon's Rage Channeler",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Creature — Human Shaman",
        text: "Whenever you cast a noncreature spell, surveil 1. (Look at the top card of your library. You may put that card into your graveyard.)\nDelirium — As long as there are four or more card types among cards in your graveyard, this creature gets +2/+2, has flying, and attacks each combat if able.",
    },
    OracleCard {
        name: "Expressive Iteration",
        mana_cost: "{U}{R}",
        colors: &[Color::Blue, Color::Red],
        type_line: "Sorcery",
        text: "Look at the top three cards of your library. Put one of them into your hand, put one of them on the bottom of your library, and exile one of them. You may play the exiled card this turn.",
    },
    OracleCard {
        name: "Fiery Islet",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life: Add {U} or {R}.\n{1}, {T}, Sacrifice this land: Draw a card.",
    },
    OracleCard {
        name: "Into the Flood Maw",
        mana_cost: "{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Gift a tapped Fish (You may promise an opponent a gift as you cast this spell. If you do, they create a tapped 1/1 blue Fish creature token before its other effects.)\nReturn target creature an opponent controls to its owner's hand. If the gift was promised, instead return target nonland permanent an opponent controls to its owner's hand.",
    },
    OracleCard {
        name: "Lava Dart",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Instant",
        text: "Lava Dart deals 1 damage to any target.\nFlashback—Sacrifice a Mountain. (You may cast this card from your graveyard for its flashback cost. Then exile it.)",
    },
    OracleCard {
        name: "Lightning Bolt",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Instant",
        text: "Lightning Bolt deals 3 damage to any target.",
    },
    OracleCard {
        name: "Meltdown",
        mana_cost: "{X}{R}",
        colors: &[Color::Red],
        type_line: "Sorcery",
        text: "Destroy each artifact with mana value X or less.",
    },
    OracleCard {
        name: "Mishra's Bauble",
        mana_cost: "{0}",
        colors: &[],
        type_line: "Artifact",
        text: "{T}, Sacrifice this artifact: Look at the top card of target player's library. Draw a card at the beginning of the next turn's upkeep.",
    },
    OracleCard {
        name: "Monastery Swiftspear",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Creature — Human Monk",
        text: "Haste\nProwess (Whenever you cast a noncreature spell, this creature gets +1/+1 until end of turn.)",
    },
    OracleCard {
        name: "Mountain",
        mana_cost: "",
        colors: &[],
        type_line: "Basic Land — Mountain",
        text: "({T}: Add {R}.)",
    },
    OracleCard {
        name: "Mutagenic Growth",
        mana_cost: "{G/P}",
        colors: &[Color::Green],
        type_line: "Instant",
        text: "({G/P} can be paid with either {G} or 2 life.)\nTarget creature gets +2/+2 until end of turn.",
    },
    OracleCard {
        name: "Mystical Dispute",
        mana_cost: "{2}{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "This spell costs {2} less to cast if it targets a blue spell.\nCounter target spell unless its controller pays {3}.",
    },
    OracleCard {
        name: "Preordain",
        mana_cost: "{U}",
        colors: &[Color::Blue],
        type_line: "Sorcery",
        text: "Scry 2, then draw a card. (To scry 2, look at the top two cards of your library, then put any number of them on the bottom and the rest on top in any order.)",
    },
    OracleCard {
        name: "Scalding Tarn",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for an Island or Mountain card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Slickshot Show-Off",
        mana_cost: "{1}{R}",
        colors: &[Color::Red],
        type_line: "Creature — Bird Wizard",
        text: "Flying, haste\nWhenever you cast a noncreature spell, this creature gets +2/+0 until end of turn.\nPlot {1}{R} (You may pay {1}{R} and exile this card from your hand. Cast it as a sorcery on a later turn without paying its mana cost. Plot only as a sorcery.)",
    },
    OracleCard {
        name: "Spell Pierce",
        mana_cost: "{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Counter target noncreature spell unless its controller pays {2}.",
    },
    OracleCard {
        name: "Steam Vents",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Island Mountain",
        text: "({T}: Add {U} or {R}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
    },
    OracleCard {
        name: "Thundering Falls",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Island Mountain",
        text: "({T}: Add {U} or {R}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
    },
    OracleCard {
        name: "Tormod's Crypt",
        mana_cost: "{0}",
        colors: &[],
        type_line: "Artifact",
        text: "{T}, Sacrifice this artifact: Exile target player's graveyard.",
    },
    OracleCard {
        name: "Unholy Heat",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Instant",
        text: "Unholy Heat deals 2 damage to target creature or planeswalker.\nDelirium — Unholy Heat deals 6 damage instead if there are four or more card types among cards in your graveyard.",
    },
    OracleCard {
        name: "Violent Urge",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Instant",
        text: "Target creature gets +1/+0 and gains first strike until end of turn.\nDelirium — If there are four or more card types among cards in your graveyard, that creature gains double strike until end of turn.",
    },
];

fn printed_cost(card: &CardDefinition) -> String {
    match &card.mana_cost {
        None => String::new(),
        Some(cost) if cost.symbols.is_empty() => ZERO_COST.into(),
        Some(cost) => cost.to_string(),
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

fn registered(name: &str) -> CardDefinition {
    card_by_name(name)
        .unwrap_or_else(|| panic!("no card named {name}"))
        .clone()
}

#[test]
fn the_oracle_table_names_every_card_of_the_prowess_list() {
    let mut listed: Vec<&str> = super::tests_decklists::PROWESS_MAIN
        .iter()
        .chain(super::tests_decklists::PROWESS_SIDEBOARD.iter())
        .map(|(name, _)| *name)
        .collect();
    listed.sort_unstable();
    listed.dedup();
    let mut named: Vec<&str> = PROWESS_ORACLE.iter().map(|oracle| oracle.name).collect();
    named.sort_unstable();
    assert_eq!(named, listed);
}

#[test]
fn every_prowess_card_has_its_oracle_text() {
    let mut mismatches = vec![];
    for oracle in &PROWESS_ORACLE {
        let actual = registered(oracle.name).rules_text;
        if actual != oracle.text {
            mismatches.push(format!(
                "{}: actual {:?}, expected {:?}",
                oracle.name, actual, oracle.text
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn every_prowess_card_has_its_oracle_cost_colors_and_types() {
    let mut mismatches = vec![];
    for oracle in &PROWESS_ORACLE {
        let card = registered(oracle.name);
        for (field, actual, expected) in [
            ("cost", printed_cost(&card), oracle.mana_cost.to_string()),
            (
                "colors",
                format!("{:?}", card.colors),
                format!("{:?}", oracle.colors),
            ),
            ("types", type_line(&card), oracle.type_line.to_string()),
        ] {
            if actual != expected {
                mismatches.push(format!(
                    "{} {field}: actual {actual:?}, expected {expected:?}",
                    oracle.name
                ));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
