use serde::{Deserialize, Serialize};

use crate::game::card::ObjectId;
use crate::game::mana::SymbolPayment;
use crate::game::stack::SpellTarget;

/// CR 602.2: an ability that a player has started to activate. It waits
/// here while the player chooses the objects that pay its costs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activation {
    pub source_id: ObjectId,
    pub ability_index: usize,
    /// CR 602.2b
    pub targets: Vec<SpellTarget>,
    /// `None` pays a mana cost that has only one possible payment.
    pub mana_payment: Option<Vec<SymbolPayment>>,
    /// The objects chosen so far, one list for each cost that needs a
    /// choice, in the order of the costs.
    pub chosen: Vec<Vec<ObjectId>>,
}
