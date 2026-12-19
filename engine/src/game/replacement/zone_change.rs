use serde::{Deserialize, Serialize};

use crate::game::card::{ObjectId, PlayerId};
use crate::game::event::{EventModification, GameEvent};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};
use crate::game::zone::ZoneType;

use super::watches;

const CHOOSE_REPLACEMENT: &str = "Choose the replacement effect to apply first";
const EXILE_INSTEAD_OF_DYING: &str = "Exile it instead of letting it die";

/// The names a replacement option uses for the zone it puts the object in.
const ZONE_NAMES: [(ZoneType, &str); 8] = [
    (ZoneType::None, "nowhere"),
    (ZoneType::Library, "its owner's library"),
    (ZoneType::Hand, "its owner's hand"),
    (ZoneType::Battlefield, "the battlefield"),
    (ZoneType::Graveyard, "its owner's graveyard"),
    (ZoneType::Stack, "the stack"),
    (ZoneType::Exile, "exile"),
    (ZoneType::Command, "the command zone"),
];

/// One replacement effect, so that it applies at most once to an event
/// (CR 614.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplacementId {
    /// The static ability at `index` among the battlefield static
    /// abilities of `source_id`.
    Ability { source_id: ObjectId, index: usize },
    /// The effect of a resolved spell or ability that says "If it would
    /// die, exile it instead."
    ExileInsteadOfDying,
}

/// A zone change and the replacement effects already applied to it. `to`
/// is the destination after those effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingZoneChange {
    pub object_id: ObjectId,
    pub from: Option<ZoneType>,
    pub to: ZoneType,
    pub battlefield_controller: Option<PlayerId>,
    pub applied: Vec<ReplacementId>,
}

impl PendingZoneChange {
    fn applying(&self, redirect: &ZoneRedirect) -> Self {
        let mut next = self.clone();
        next.to = redirect.destination;
        next.applied.push(redirect.id);
        next
    }
}

/// A replacement effect that puts the object in a different zone.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ZoneRedirect {
    id: ReplacementId,
    is_self_replacement: bool,
    destination: ZoneType,
}

/// The replacement effects that may apply next to a zone change.
enum Choices {
    None,
    /// One effect applies, or every choice ends in the same zone.
    Forced(ZoneRedirect),
    /// CR 616.1: the affected player chooses one of these.
    Open(Vec<ZoneRedirect>),
}

impl GameState {
    /// CR 614.6, 616.1: the zone `object_id` goes to after the replacement
    /// effects that watch this zone change. `None` when the affected player
    /// must choose which effect applies first; the change then waits in
    /// `pending_zone_changes`. The replaced event never happens, so
    /// nothing triggers on it.
    pub(crate) fn destination_after_replacements(
        &mut self,
        object_id: ObjectId,
        from: Option<ZoneType>,
        to: ZoneType,
        battlefield_controller: Option<&PlayerId>,
    ) -> Option<ZoneType> {
        if self.is_waiting_on_zone_change(object_id) {
            return None;
        }
        let change = PendingZoneChange {
            object_id,
            from,
            to,
            battlefield_controller: battlefield_controller.cloned(),
            applied: vec![],
        };
        match self.apply_forced_replacements(change) {
            Ok(change) => Some(change.to),
            Err(change) => {
                self.pending_zone_changes.push(change);
                None
            }
        }
    }

    fn is_waiting_on_zone_change(&self, object_id: ObjectId) -> bool {
        self.waiting_zone_changes()
            .any(|change| change.object_id == object_id)
    }

    /// Whether a zone change waits on a replacement choice, asked or not.
    pub(crate) fn has_waiting_zone_change(&self) -> bool {
        self.waiting_zone_changes().next().is_some()
    }

    fn waiting_zone_changes(&self) -> impl Iterator<Item = &PendingZoneChange> {
        let asked = self.pending_decision.as_ref().and_then(|decision| {
            match &decision.continuation.answer {
                AnswerContinuation::ZoneReplacement { change, .. } => Some(change),
                _ => None,
            }
        });
        asked.into_iter().chain(&self.pending_zone_changes)
    }

    /// Asks the affected player about the first waiting zone change. A
    /// change whose object left the zone it was leaving is dropped, and a
    /// change that no longer needs a choice completes. Returns whether the
    /// game now waits on that decision. `continuation` makes the work that
    /// resumes once every waiting change is done.
    pub(crate) fn ask_zone_change_choice(
        &mut self,
        continuation: impl Fn() -> Continuation,
    ) -> bool {
        while self.pending_decision.is_none() && !self.pending_zone_changes.is_empty() {
            let change = self.pending_zone_changes.remove(0);
            let current = self.find_zone(change.object_id).map(|(zone, _)| zone);
            if current == change.from
                && self.objects.contains_key(&change.object_id)
                && self.continue_zone_change(change, continuation())
            {
                return true;
            }
        }
        false
    }

    /// CR 616.1f: applies `chosen` to the waiting change, then goes on with
    /// the effects that apply to the new event. Returns whether another
    /// choice is needed. `None` when `chosen` is not one of the effects the
    /// player may choose now.
    pub(crate) fn choose_zone_replacement(
        &mut self,
        change: PendingZoneChange,
        chosen: ReplacementId,
        continuation: Continuation,
    ) -> Option<bool> {
        let Choices::Open(redirects) = self.choices(&change) else {
            return None;
        };
        let redirect = redirects.iter().find(|redirect| redirect.id == chosen)?;
        Some(self.continue_zone_change(change.applying(redirect), continuation))
    }

    /// Applies the effects that need no choice and moves the object, or asks
    /// for the next choice. Returns whether it asked.
    fn continue_zone_change(
        &mut self,
        change: PendingZoneChange,
        continuation: Continuation,
    ) -> bool {
        match self.apply_forced_replacements(change) {
            Ok(change) => {
                self.place_object(
                    change.object_id,
                    change.from,
                    change.to,
                    change.battlefield_controller.as_ref(),
                );
                false
            }
            Err(change) => self.ask_replacement(change, continuation),
        }
    }

    fn ask_replacement(&mut self, change: PendingZoneChange, continuation: Continuation) -> bool {
        let Choices::Open(redirects) = self.choices(&change) else {
            return false;
        };
        let Some(player_id) = self.zone_change_chooser(&change) else {
            return false;
        };
        let options = redirects
            .iter()
            .map(|redirect| self.redirect_label(redirect))
            .collect();
        let ids = redirects.iter().map(|redirect| redirect.id).collect();
        self.pending_decision = Some(PendingDecision {
            player_id,
            kind: DecisionKind::ChooseMode {
                min: 1,
                max: 1,
                options,
            },
            prompt: CHOOSE_REPLACEMENT.into(),
            continuation: Continuation {
                answer: AnswerContinuation::ZoneReplacement {
                    change,
                    options: ids,
                },
                ..continuation
            },
        });
        true
    }

    /// CR 616.1: the affected object's controller chooses, or its owner if
    /// it has no controller. Only objects on the battlefield and on the
    /// stack have a controller (CR 108.4).
    fn zone_change_chooser(&self, change: &PendingZoneChange) -> Option<PlayerId> {
        let card = self.objects.get(&change.object_id)?;
        Some(match change.from {
            Some(ZoneType::Battlefield | ZoneType::Stack) => card.controller().clone(),
            _ => card.owner.clone(),
        })
    }

    fn redirect_label(&self, redirect: &ZoneRedirect) -> String {
        let zone = ZONE_NAMES
            .iter()
            .find(|(zone, _)| *zone == redirect.destination)
            .map_or("", |(_, name)| name);
        match redirect.id {
            ReplacementId::Ability { source_id, .. } => {
                let name = self
                    .objects
                    .get(&source_id)
                    .map_or("", |source| source.definition.name.as_str());
                format!("{name}: put it into {zone} instead")
            }
            ReplacementId::ExileInsteadOfDying => EXILE_INSTEAD_OF_DYING.into(),
        }
    }

    /// Applies replacement effects while none of them needs a choice.
    /// `Err` holds the change at the point where the affected player must
    /// choose.
    fn apply_forced_replacements(
        &self,
        mut change: PendingZoneChange,
    ) -> Result<PendingZoneChange, PendingZoneChange> {
        loop {
            match self.choices(&change) {
                Choices::None => return Ok(change),
                Choices::Forced(redirect) => change = change.applying(&redirect),
                Choices::Open(_) => return Err(change),
            }
        }
    }

    /// The player is asked only when the choice changes the zone the object
    /// ends in. When every choice ends in the same zone, the first effect
    /// found applies. CR 616.1 lets the player choose then too, and the
    /// object ends in the same zone either way.
    fn choices(&self, change: &PendingZoneChange) -> Choices {
        let redirects = self.candidates(change);
        if redirects.len() > 1 && self.choice_changes_outcome(change, &redirects) {
            return Choices::Open(redirects);
        }
        redirects
            .into_iter()
            .next()
            .map_or(Choices::None, Choices::Forced)
    }

    fn choice_changes_outcome(
        &self,
        change: &PendingZoneChange,
        redirects: &[ZoneRedirect],
    ) -> bool {
        let mut outcomes = redirects
            .iter()
            .map(|redirect| self.outcomes(&change.applying(redirect)));
        let Some(first) = outcomes.next() else {
            return false;
        };
        outcomes.any(|other| other != first)
    }

    /// Every zone the object can end in from `change`, sorted by the order
    /// of `ZONE_NAMES`. Each step applies one more effect, and CR 614.5
    /// lets each effect apply once, so the search ends.
    fn outcomes(&self, change: &PendingZoneChange) -> Vec<ZoneType> {
        let redirects = self.candidates(change);
        if redirects.is_empty() {
            return vec![change.to];
        }
        let reachable: Vec<ZoneType> = redirects
            .iter()
            .flat_map(|redirect| self.outcomes(&change.applying(redirect)))
            .collect();
        ZONE_NAMES
            .iter()
            .map(|(zone, _)| *zone)
            .filter(|zone| reachable.contains(zone))
            .collect()
    }

    /// CR 616.1a: while a self-replacement effect applies, one of them is
    /// chosen before any other effect.
    fn candidates(&self, change: &PendingZoneChange) -> Vec<ZoneRedirect> {
        let mut redirects = self.applicable_redirects(change);
        if redirects
            .iter()
            .any(|redirect| redirect.is_self_replacement)
        {
            redirects.retain(|redirect| redirect.is_self_replacement);
        }
        redirects
    }

    /// CR 614.5, 616.1f: the effects that would now apply to the event, not
    /// counting any that already applied to it.
    fn applicable_redirects(&self, change: &PendingZoneChange) -> Vec<ZoneRedirect> {
        if change.from == Some(change.to) {
            return vec![];
        }
        let Some(card) = self.objects.get(&change.object_id) else {
            return vec![];
        };
        let event = GameEvent::ZoneChange {
            object_id: change.object_id,
            from: change.from,
            to: change.to,
            owner: card.owner.clone(),
            controller: card.controller().clone(),
        };
        let mut redirects: Vec<ZoneRedirect> = self
            .zone_replacements()
            .into_iter()
            .filter(|replacement| {
                !change.applied.contains(&replacement.id)
                    && watches(&replacement.applies_to, change.from, change.to)
                    && self.replacement_applies(replacement, change.object_id, &event)
            })
            .filter_map(|replacement| match replacement.modification {
                EventModification::RedirectToZone(destination) if destination != change.to => {
                    Some(ZoneRedirect {
                        id: replacement.id,
                        is_self_replacement: replacement.is_self_replacement,
                        destination,
                    })
                }
                _ => None,
            })
            .collect();

        let dies = change.from == Some(ZoneType::Battlefield) && change.to == ZoneType::Graveyard;
        if dies
            && !change.applied.contains(&ReplacementId::ExileInsteadOfDying)
            && self.is_exiled_instead_of_dying(change.object_id)
        {
            redirects.push(ZoneRedirect {
                id: ReplacementId::ExileInsteadOfDying,
                is_self_replacement: false,
                destination: ZoneType::Exile,
            });
        }
        redirects
    }
}
