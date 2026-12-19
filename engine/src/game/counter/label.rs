use super::CounterType;
use crate::game::text::lower_words;

impl CounterType {
    /// The counter as a card names it: "+1/+1", "stun" or "oil".
    pub fn label(&self) -> String {
        match self {
            Self::PowerToughness(modifier) => {
                format!("{:+}/{:+}", modifier.power, modifier.toughness)
            }
            Self::Named(name) => name.clone(),
            other => lower_words(&format!("{other:?}")),
        }
    }
}
