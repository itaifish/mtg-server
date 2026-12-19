use serde::{Deserialize, Serialize};

use crate::game::card::{ObjectId, PlayerId};
use crate::game::event::DamageTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, LifelinkGain, PendingDecision,
    ZoneStay,
};

const CHOOSE_DAMAGE_EFFECT: &str = "Choose the effect to apply first to the damage";
const ONE_EFFECT: u32 = 1;

/// One replacement or prevention effect that changes a damage event, so
/// that it applies at most once to that event (CR 614.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageReplacementId {
    /// CR 614.1a: the damage bonus at `index` among the noncombat damage
    /// bonuses of the permanent `source_id`.
    Bonus { source_id: ObjectId, index: usize },
    /// CR 615.8: the shield that waits for the source of the damage.
    Shield,
}

/// CR 120.4b: damage that would be dealt and the replacement effects
/// already applied to it. `amount` is the damage after those effects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingDamage {
    pub source: ObjectId,
    /// CR 113.7a, 400.7: the object `source` is as it deals the damage.
    pub dealt_as: Option<ZoneStay>,
    pub source_controller: Option<PlayerId>,
    pub target: DamageTarget,
    pub amount: u32,
    pub is_combat: bool,
    pub applied: Vec<DamageReplacementId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DamageChange {
    /// CR 614.1a
    Add(u32),
    /// CR 615.1
    Prevent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DamageReplacement {
    id: DamageReplacementId,
    change: DamageChange,
}

enum Choices {
    None,
    /// One effect applies, or the order does not change the outcome.
    Forced(DamageReplacement),
    /// CR 616.1: the affected player chooses one of these.
    Open(Vec<DamageReplacement>),
}

impl GameState {
    /// CR 120.4b, 616.1: applies the effects that change `damage` and deals
    /// it. When the affected player must choose which effect applies
    /// first, the damage waits in `pending_damage` and nothing is dealt.
    pub(crate) fn deal_after_replacements(
        &mut self,
        damage: PendingDamage,
    ) -> Option<LifelinkGain> {
        match self.apply_forced_damage_replacements(damage) {
            Ok(gain) => gain,
            Err(damage) => {
                self.pending_damage.push(damage);
                None
            }
        }
    }

    /// CR 616.1, 101.4: asks the affected player about the waiting damage
    /// that is next in APNAP order, unless it no longer needs a choice.
    /// `continuation` makes the work that resumes once no damage waits.
    pub(crate) fn ask_damage_choice(&mut self, continuation: impl Fn() -> Continuation) -> bool {
        while self.pending_decision.is_none() {
            let Some(index) = self.next_damage_index() else {
                break;
            };
            let damage = self.pending_damage.remove(index);
            // CR 120.1a
            if self.can_receive_damage(&damage.target)
                && self.continue_damage(damage, continuation())
            {
                return true;
            }
        }
        false
    }

    /// CR 616.1, 101.4: the index of the waiting damage whose player
    /// chooses next. The active player chooses first, then each other
    /// player in turn order. CR 101.4d: every waiting damage is read again
    /// after each choice, so the order starts again.
    fn next_damage_index(&self) -> Option<usize> {
        (0..self.pending_damage.len()).min_by_key(|index| {
            self.damage_chooser(&self.pending_damage[*index])
                .and_then(|player_id| self.apnap_position(&player_id))
        })
    }

    /// CR 101.4: how many players choose before `player_id`.
    fn apnap_position(&self, player_id: &str) -> Option<usize> {
        let players = self.living_turn_order.len();
        (0..players).position(|offset| {
            self.living_turn_order[(self.active_player_index + offset) % players] == player_id
        })
    }

    /// CR 616.1f: applies `chosen` to the waiting damage, then goes on with
    /// the effects that apply to the new event. Returns whether another
    /// choice is needed. `None` when `chosen` is not one of the effects the
    /// player may choose now.
    pub(crate) fn choose_damage_replacement(
        &mut self,
        mut damage: PendingDamage,
        chosen: DamageReplacementId,
        continuation: Continuation,
    ) -> Option<bool> {
        let Choices::Open(replacements) = self.damage_choices(&damage) else {
            return None;
        };
        let replacement = replacements
            .into_iter()
            .find(|replacement| replacement.id == chosen)?;
        if self.apply_damage_replacement(&mut damage, replacement) {
            return Some(false);
        }
        Some(self.continue_damage(damage, continuation))
    }

    /// CR 616.1f: applies the effects that need no choice, then deals the
    /// damage or asks for the next choice. Returns whether it asked.
    fn continue_damage(&mut self, damage: PendingDamage, continuation: Continuation) -> bool {
        match self.apply_forced_damage_replacements(damage) {
            Ok(gain) => {
                // CR 702.15b
                if let Some(LifelinkGain { controller, amount }) = gain {
                    self.gain_life(&controller, amount);
                }
                false
            }
            Err(damage) => self.ask_damage_replacement(damage, continuation),
        }
    }

    /// CR 616.1: the affected player chooses which effect applies first.
    fn ask_damage_replacement(
        &mut self,
        damage: PendingDamage,
        continuation: Continuation,
    ) -> bool {
        let Choices::Open(replacements) = self.damage_choices(&damage) else {
            return false;
        };
        let Some(player_id) = self.damage_chooser(&damage) else {
            return false;
        };
        let options = replacements
            .iter()
            .map(|replacement| self.damage_replacement_label(&damage, replacement))
            .collect();
        let ids = replacements
            .iter()
            .map(|replacement| replacement.id)
            .collect();
        self.pending_decision = Some(PendingDecision {
            player_id,
            kind: DecisionKind::ChooseMode {
                min: ONE_EFFECT,
                max: ONE_EFFECT,
                options,
            },
            prompt: CHOOSE_DAMAGE_EFFECT.into(),
            continuation: Continuation {
                answer: AnswerContinuation::DamageReplacement {
                    damage,
                    options: ids,
                },
                ..continuation
            },
        });
        true
    }

    /// CR 616.1: the affected player chooses, or the controller of the
    /// affected permanent.
    fn damage_chooser(&self, damage: &PendingDamage) -> Option<PlayerId> {
        match &damage.target {
            DamageTarget::Player(player_id) => Some(player_id.clone()),
            DamageTarget::Object(object_id) => self
                .objects
                .get(object_id)
                .map(|card| card.controller().clone()),
        }
    }

    fn damage_replacement_label(
        &self,
        damage: &PendingDamage,
        replacement: &DamageReplacement,
    ) -> String {
        let name_of = |object_id: ObjectId| {
            self.objects
                .get(&object_id)
                .map_or("", |card| card.definition.name.as_str())
        };
        match (replacement.id, replacement.change) {
            (DamageReplacementId::Bonus { source_id, .. }, DamageChange::Add(amount)) => {
                format!("{}: it deals {amount} more damage", name_of(source_id))
            }
            _ => {
                let deflector = self
                    .shield_index(damage)
                    .and_then(|index| self.turn_trackers.deflections.get(index))
                    .map_or("", |shield| name_of(shield.deflector));
                format!("{deflector}: prevent the damage")
            }
        }
    }

    /// CR 616.1e, 616.1f: applies effects while none of them needs a
    /// choice, then deals the damage. `Err` holds the damage at the point
    /// where the affected player must choose.
    fn apply_forced_damage_replacements(
        &mut self,
        mut damage: PendingDamage,
    ) -> Result<Option<LifelinkGain>, PendingDamage> {
        loop {
            match self.damage_choices(&damage) {
                Choices::None => return Ok(self.deal_replaced_damage(damage)),
                Choices::Forced(replacement) => {
                    if self.apply_damage_replacement(&mut damage, replacement) {
                        return Ok(None);
                    }
                }
                Choices::Open(_) => return Err(damage),
            }
        }
    }

    /// CR 615.6: returns whether the effect prevented the damage, which
    /// ends the event.
    fn apply_damage_replacement(
        &mut self,
        damage: &mut PendingDamage,
        replacement: DamageReplacement,
    ) -> bool {
        damage.applied.push(replacement.id);
        match replacement.change {
            DamageChange::Add(amount) => {
                damage.amount += amount;
                false
            }
            DamageChange::Prevent => {
                self.deflect(damage);
                true
            }
        }
    }

    /// CR 615.5, 615.8: the shield stops the damage and is used up, and its
    /// spell then deals that much damage to the controller of the source.
    fn deflect(&mut self, damage: &PendingDamage) {
        let Some(index) = self.shield_index(damage) else {
            return;
        };
        let shield = self.turn_trackers.deflections.remove(index);
        self.log_damage_prevented(
            shield.deflector,
            damage.source,
            &damage.target,
            damage.amount,
        );
        if let Some(controller) = &damage.source_controller {
            let reflected = DamageTarget::Player(controller.clone());
            self.deal_damage(shield.deflector, reflected, damage.amount, false);
        }
    }

    fn shield_index(&self, damage: &PendingDamage) -> Option<usize> {
        let DamageTarget::Player(player_id) = &damage.target else {
            return None;
        };
        self.deflection_index(player_id, damage.source, damage.dealt_as)
    }

    /// CR 616.1: the player is asked only when the order changes the
    /// outcome. A bonus that applies before the shield adds to the damage
    /// the shield prevents and its spell deals back; it has nothing to add
    /// to once the shield applied. Bonuses add up in any order, and the
    /// shields of one source prevent the same damage.
    fn damage_choices(&self, damage: &PendingDamage) -> Choices {
        let bonuses = self.applicable_damage_bonuses(damage);
        let shield = self.shield_index(damage).map(|_| DamageReplacement {
            id: DamageReplacementId::Shield,
            change: DamageChange::Prevent,
        });
        match (bonuses.first().copied(), shield) {
            (None, None) => Choices::None,
            (Some(only), None) | (None, Some(only)) => Choices::Forced(only),
            // The shield ends the event. Without the controller of the
            // source there is no damage to deal back, so the bonus changes
            // nothing whichever one applies first.
            (Some(_), Some(shield)) if damage.source_controller.is_none() => {
                Choices::Forced(shield)
            }
            (Some(_), Some(shield)) => Choices::Open(bonuses.into_iter().chain([shield]).collect()),
        }
    }

    /// CR 614.1a, 614.5: the bonuses that add to noncombat damage that a
    /// source of their controller deals to an opponent or to a permanent
    /// of an opponent, not counting any that already applied.
    fn applicable_damage_bonuses(&self, damage: &PendingDamage) -> Vec<DamageReplacement> {
        let Some(controller) = damage
            .source_controller
            .as_ref()
            .filter(|_| !damage.is_combat)
            .filter(|controller| self.damages_an_opponent_of(controller, &damage.target))
        else {
            return vec![];
        };
        let mut seen: Vec<ObjectId> = vec![];
        self.noncombat_damage_bonuses(controller)
            .into_iter()
            .filter(|(_, amount)| *amount > 0)
            .map(|(source_id, amount)| {
                let index = seen.iter().filter(|other| **other == source_id).count();
                seen.push(source_id);
                DamageReplacement {
                    id: DamageReplacementId::Bonus { source_id, index },
                    change: DamageChange::Add(amount),
                }
            })
            .filter(|bonus| !damage.applied.contains(&bonus.id))
            .collect()
    }
}
