use tracing::warn;

use crate::conversions::CardRecord;

use super::GameStore;

/// Scryfall joins the faces of a split or double-faced card with this
/// separator ("Wear // Tear"). The indexes and the lookup below must use the
/// same expression, or Postgres cannot match the lookup to an index.
const CARD_INDEX_STATEMENTS: [&str; 3] = [
    "CREATE INDEX IF NOT EXISTS idx_cards_name ON cards (name)",
    "CREATE INDEX IF NOT EXISTS idx_cards_front_face ON cards (split_part(name, ' // ', 1))",
    "CREATE INDEX IF NOT EXISTS idx_cards_back_face ON cards (split_part(name, ' // ', 2))",
];

/// Each branch reads one index. An exact full name wins over a face name.
const CARD_BY_NAME_SQL: &str = "(SELECT name, oracle_id, type_line, mana_cost, oracle_text, \
         power, toughness, loyalty, colors, scryfall_json \
     FROM cards WHERE name = $1 LIMIT 1) \
     UNION ALL \
     (SELECT name, oracle_id, type_line, mana_cost, oracle_text, \
         power, toughness, loyalty, colors, scryfall_json \
     FROM cards WHERE split_part(name, ' // ', 1) = $1 LIMIT 1) \
     UNION ALL \
     (SELECT name, oracle_id, type_line, mana_cost, oracle_text, \
         power, toughness, loyalty, colors, scryfall_json \
     FROM cards WHERE split_part(name, ' // ', 2) = $1 LIMIT 1) \
     LIMIT 1";

impl GameStore {
    /// Creates the name indexes of the `cards` table. The seed binary creates
    /// the table, so a server that starts before the first seed logs a warning
    /// and serves card lookups as not found until the next start.
    pub async fn migrate_card_lookup(&self) {
        for statement in CARD_INDEX_STATEMENTS {
            if let Err(error) = self.db.execute(statement, &[]).await {
                warn!(%error, statement, "card index migration failed");
                return;
            }
        }
    }

    /// One card from the seeded `cards` table, by exact name or either face
    /// name. The table holds Scryfall's oracle data for every card, not only
    /// the cards this server can play.
    pub async fn card_record(&self, name: &str) -> Result<Option<CardRecord>, anyhow::Error> {
        let row = self.db.query_opt(CARD_BY_NAME_SQL, &[&name]).await?;
        match row {
            Some(row) => Ok(Some(CardRecord::from_row(&row)?)),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests;
