use super::card_by_name;
use crate::game::card::CardDefinition;
use crate::game::mana::Color;

/// Scryfall prints {0} for a mana cost with no symbols.
const ZERO_COST: &str = "{0}";
const TYPE_SEPARATOR: &str = " — ";
const WORD_SEPARATOR: &str = " ";

/// The Scryfall oracle text of a card or a face, fetched on 2026-12-16.
struct OracleCard {
    name: &'static str,
    mana_cost: &'static str,
    colors: &'static [Color],
    type_line: &'static str,
    text: &'static str,
}

const AFFINITY_ORACLE: [OracleCard; 29] = [
    OracleCard {
        name: "Salvage Titan",
        mana_cost: "{4}{B}{B}",
        colors: &[Color::Black],
        type_line: "Artifact Creature — Golem",
        text: "You may sacrifice three artifacts rather than pay this spell's mana cost.\nExile three artifact cards from your graveyard: Return this card from your graveyard to your hand.",
    },
    OracleCard {
        name: "Arcbound Ravager",
        mana_cost: "{2}",
        colors: &[],
        type_line: "Artifact Creature — Beast",
        text: "Sacrifice an artifact: Put a +1/+1 counter on this creature.\nModular 1 (This creature enters with a +1/+1 counter on it. When it dies, you may put its +1/+1 counters on target artifact creature.)",
    },
    OracleCard {
        name: "Emry, Lurker of the Loch",
        mana_cost: "{2}{U}",
        colors: &[Color::Blue],
        type_line: "Legendary Creature — Merfolk Wizard",
        text: "Affinity for artifacts (This spell costs {1} less to cast for each artifact you control.)\nWhen Emry enters, mill four cards.\n{T}: Choose target artifact card in your graveyard. You may cast that card this turn. (You still pay its costs. Timing rules still apply.)",
    },
    OracleCard {
        name: "Pinnacle Emissary",
        mana_cost: "{1}{U}{R}",
        colors: &[Color::Blue, Color::Red],
        type_line: "Artifact Creature — Robot",
        text: "Whenever you cast an artifact spell, create a 1/1 colorless Drone artifact creature token with flying and \"This token can block only creatures with flying.\"\nWarp {U/R} (You may cast this card from your hand for its warp cost. Exile this creature at the beginning of the next end step, then you may cast it from exile on a later turn.)",
    },
    OracleCard {
        name: "Kappa Cannoneer",
        mana_cost: "{5}{U}",
        colors: &[Color::Blue],
        type_line: "Artifact Creature — Turtle Warrior",
        text: "Improvise (Your artifacts can help cast this spell. Each artifact you tap after you're done activating mana abilities pays for {1}.)\nWard {4}\nWhenever this creature or another artifact you control enters, put a +1/+1 counter on this creature. It can't be blocked this turn.",
    },
    OracleCard {
        name: "Krang, Master Mind",
        mana_cost: "{6}{U}{U}",
        colors: &[Color::Blue],
        type_line: "Legendary Artifact Creature — Utrom Warrior",
        text: "Affinity for artifacts (This spell costs {1} less to cast for each artifact you control.)\nWhen Krang enters, if you have fewer than four cards in hand, draw cards equal to the difference.\nKrang gets +1/+0 for each other artifact you control.",
    },
    OracleCard {
        name: "Mishra's Bauble",
        mana_cost: "{0}",
        colors: &[],
        type_line: "Artifact",
        text: "{T}, Sacrifice this artifact: Look at the top card of target player's library. Draw a card at the beginning of the next turn's upkeep.",
    },
    OracleCard {
        name: "Engineered Explosives",
        mana_cost: "{X}",
        colors: &[],
        type_line: "Artifact",
        text: "Sunburst (This artifact enters with a charge counter on it for each color of mana spent to cast it.)\n{2}, Sacrifice this artifact: Destroy each nonland permanent with mana value equal to the number of charge counters on this artifact.",
    },
    OracleCard {
        name: "Claws of Gix",
        mana_cost: "{0}",
        colors: &[],
        type_line: "Artifact",
        text: "{1}, Sacrifice a permanent: You gain 1 life.",
    },
    OracleCard {
        name: "Welding Jar",
        mana_cost: "{0}",
        colors: &[],
        type_line: "Artifact",
        text: "Sacrifice this artifact: Regenerate target artifact.",
    },
    OracleCard {
        name: "Mox Opal",
        mana_cost: "{0}",
        colors: &[],
        type_line: "Legendary Artifact",
        text: "Metalcraft — {T}: Add one mana of any color. Activate only if you control three or more artifacts.",
    },
    OracleCard {
        name: "Pithing Needle",
        mana_cost: "{1}",
        colors: &[],
        type_line: "Artifact",
        text: "As this artifact enters, choose a card name.\nActivated abilities of sources with the chosen name can't be activated unless they're mana abilities.",
    },
    OracleCard {
        name: "Shadowspear",
        mana_cost: "{1}",
        colors: &[],
        type_line: "Legendary Artifact — Equipment",
        text: "Equipped creature gets +1/+1 and has trample and lifelink.\n{1}: Permanents your opponents control lose hexproof and indestructible until end of turn.\nEquip {2}",
    },
    OracleCard {
        name: "Skateboard",
        mana_cost: "{1}",
        colors: &[],
        type_line: "Artifact — Equipment",
        text: "When this Equipment enters, tap target permanent.\nEquipped creature gets +1/+0 and has haste.\nEquip {1} ({1}: Attach to target creature you control. Equip only as a sorcery.)",
    },
    OracleCard {
        name: "Sink into Stupor",
        mana_cost: "{1}{U}{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Return target spell or nonland permanent an opponent controls to its owner's hand.",
    },
    OracleCard {
        name: "Soporific Springs",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {U}.",
    },
    OracleCard {
        name: "Urza's Saga",
        mana_cost: "",
        colors: &[],
        type_line: "Enchantment Land — Urza's Saga",
        text: "(As this Saga enters and after your draw step, add a lore counter. Sacrifice after III.)\nI — This Saga gains \"{T}: Add {C}.\"\nII — This Saga gains \"{2}, {T}: Create a 0/0 colorless Construct artifact creature token with 'This token gets +1/+1 for each artifact you control.'\"\nIII — Search your library for an artifact card with mana cost {0} or {1}, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Weapons Manufacturing",
        mana_cost: "{1}{R}",
        colors: &[Color::Red],
        type_line: "Enchantment",
        text: "Whenever a nontoken artifact you control enters, create a colorless artifact token named Munitions with \"When this token leaves the battlefield, it deals 2 damage to any target.\"",
    },
    OracleCard {
        name: "Steam Vents",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Island Mountain",
        text: "({T}: Add {U} or {R}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
    },
    OracleCard {
        name: "Spirebluff Canal",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "This land enters tapped unless you control two or fewer other lands.\n{T}: Add {U} or {R}.",
    },
    OracleCard {
        name: "Fiery Islet",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life: Add {U} or {R}.\n{1}, {T}, Sacrifice this land: Draw a card.",
    },
    OracleCard {
        name: "Shivan Reef",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}: Add {C}.\n{T}: Add {U} or {R}. This land deals 1 damage to you.",
    },
    OracleCard {
        name: "Vexing Bauble",
        mana_cost: "{1}",
        colors: &[],
        type_line: "Artifact",
        text: "Whenever a player casts a spell, if no mana was spent to cast it, counter that spell.\n{1}, {T}, Sacrifice this artifact: Draw a card.",
    },
    OracleCard {
        name: "Consign to Memory",
        mana_cost: "{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Replicate {1} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\nCounter target triggered ability or colorless spell.",
    },
    OracleCard {
        name: "Galvanic Blast",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Instant",
        text: "Galvanic Blast deals 2 damage to any target.\nMetalcraft — Galvanic Blast deals 4 damage instead if you control three or more artifacts.",
    },
    OracleCard {
        name: "Shattering Spree",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Sorcery",
        text: "Replicate {R} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\nDestroy target artifact.",
    },
    OracleCard {
        name: "Damping Sphere",
        mana_cost: "{2}",
        colors: &[],
        type_line: "Artifact",
        text: "If a land is tapped for two or more mana, it produces {C} instead of any other type and amount.\nEach spell a player casts costs {1} more to cast for each other spell that player has cast this turn.",
    },
    OracleCard {
        name: "Whipflare",
        mana_cost: "{1}{R}",
        colors: &[Color::Red],
        type_line: "Sorcery",
        text: "Whipflare deals 2 damage to each nonartifact creature.",
    },
    OracleCard {
        name: "Metallic Rebuke",
        mana_cost: "{2}{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Improvise (Your artifacts can help cast this spell. Each artifact you tap after you're done activating mana abilities pays for {1}.)\nCounter target spell unless its controller pays {3}.",
    },
];

/// The registered card or the face of a registered card with this name.
fn face(name: &str) -> CardDefinition {
    if let Some(card) = card_by_name(name) {
        return card.clone();
    }
    super::all_card_names()
        .into_iter()
        .filter_map(card_by_name)
        .filter_map(|card| card.back_face.as_deref())
        .find(|back| back.name == name)
        .unwrap_or_else(|| panic!("no card or face named {name}"))
        .clone()
}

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

#[test]
fn every_affinity_card_has_its_oracle_text() {
    for oracle in &AFFINITY_ORACLE {
        assert_eq!(face(oracle.name).rules_text, oracle.text, "{}", oracle.name);
    }
}

#[test]
fn every_affinity_card_has_its_oracle_cost_colors_and_types() {
    for oracle in &AFFINITY_ORACLE {
        let card = face(oracle.name);
        assert_eq!(printed_cost(&card), oracle.mana_cost, "{}", oracle.name);
        assert_eq!(card.colors, oracle.colors, "{}", oracle.name);
        assert_eq!(type_line(&card), oracle.type_line, "{}", oracle.name);
    }
}
