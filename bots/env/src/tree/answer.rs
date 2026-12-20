//! The answer to a decision the engine waits on, such as a trigger's
//! targets, the cards to discard, a search, a color or a card name. A
//! choice of several objects or modes is one pick per sub-point.

use mtg_bots_contract::constants::MAX_CANDIDATES;
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::view::Candidate;
use mtg_bots_contract::vocab::{CandKind, Color, DecisionKind, Vocabulary};
use mtg_engine::action::GameAction;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::effect::extended::ExtendedAnswer;
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::{
    AnswerContinuation, DecisionAnswer, DecisionKind as EngineKind, PendingDecision,
};
use mtg_engine::game::zone::ZoneType;

use super::card_names::{name_choices, OptionChoice};
use super::cast::ORDERED_TARGETS;
use super::parts::option_part;
use super::{candidate, may_stop, with_index, Build, Child, Ctx, Expansion};
use crate::fault::EnvFault;

/// What a `ChooseMode` decision's options are, from the continuation that
/// asked it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Options {
    Modes,
    Colors,
    CardNames,
    CreatureTypes,
}

fn options_of(decision: &PendingDecision) -> Options {
    match &decision.continuation.answer {
        AnswerContinuation::Extended(ExtendedAnswer::ColorAsEnters { .. }) => Options::Colors,
        AnswerContinuation::Extended(ExtendedAnswer::NameChoice { .. }) => Options::CardNames,
        AnswerContinuation::Extended(ExtendedAnswer::CreatureTypeAsEnters { .. }) => {
            Options::CreatureTypes
        }
        _ => Options::Modes,
    }
}

/// The sub-point kind of each decision, and of each kind of options.
fn decision_kind(kind: &EngineKind, options: Options, targets: bool) -> DecisionKind {
    match (kind, options) {
        (EngineKind::YesNo, _) => DecisionKind::YesNo,
        (EngineKind::ChooseObjects { .. }, _) if targets => DecisionKind::Target,
        (EngineKind::ChooseObjects { .. }, _) => DecisionKind::ChooseObjects,
        (EngineKind::ChooseNumber { .. }, _) => DecisionKind::ChooseNumber,
        (EngineKind::ChooseMode { .. }, Options::Colors) => DecisionKind::ChooseColor,
        (EngineKind::ChooseMode { .. }, Options::CardNames) => DecisionKind::ChooseCardName,
        (EngineKind::ChooseMode { .. }, Options::CreatureTypes) => DecisionKind::ChooseCreatureType,
        (EngineKind::ChooseMode { .. }, Options::Modes) => DecisionKind::ChooseMode,
        (EngineKind::OrderObjects { .. }, _) => DecisionKind::OrderObjects,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    Index(u32),
    Target(SpellTarget),
    Object(ObjectId),
}

#[derive(Debug, Clone)]
pub(crate) struct AnswerBuild {
    kind: EngineKind,
    options: Options,
    /// The decision picks the targets of a triggered ability, one slot
    /// after the other, so the picks are in order rather than a set.
    targets: bool,
    picks: Vec<Pick>,
    /// The letters of a card name picked so far.
    name_prefix: String,
}

impl AnswerBuild {
    pub(crate) fn new(decision: &PendingDecision) -> Self {
        Self {
            kind: decision.kind.clone(),
            options: options_of(decision),
            targets: matches!(
                decision.continuation.answer,
                AnswerContinuation::TriggerTargets { .. }
            ),
            picks: vec![],
            name_prefix: String::new(),
        }
    }

    fn kind(&self) -> DecisionKind {
        decision_kind(&self.kind, self.options, self.targets)
    }

    fn picked(&self, pick: Pick) -> Self {
        let mut next = self.clone();
        next.picks.push(pick);
        next
    }

    fn answer(&self, picks: &[Pick]) -> DecisionAnswer {
        match &self.kind {
            EngineKind::ChooseObjects { .. } => DecisionAnswer::Objects(
                picks
                    .iter()
                    .filter_map(|pick| match pick {
                        Pick::Target(target) => Some(target.clone()),
                        _ => None,
                    })
                    .collect(),
            ),
            EngineKind::OrderObjects { .. } => DecisionAnswer::Order(
                picks
                    .iter()
                    .filter_map(|pick| match pick {
                        Pick::Object(object) => Some(*object),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => DecisionAnswer::Modes(
                picks
                    .iter()
                    .filter_map(|pick| match pick {
                        Pick::Index(index) => Some(*index),
                        _ => None,
                    })
                    .collect(),
            ),
        }
    }

    fn submit(answer: DecisionAnswer) -> Vec<GameAction> {
        vec![GameAction::MakeChoice { answer }]
    }

    /// A pick that ends the decision when it is the last one allowed.
    fn pick_child(&self, candidate: Candidate, pick: Pick, max: usize) -> Child {
        let mut picks = self.picks.clone();
        picks.push(pick.clone());
        if picks.len() >= max {
            return Child::complete(candidate, Self::submit(self.answer(&picks)));
        }
        Child::build(candidate, Build::Answer(self.picked(pick)))
    }

    fn stop_child(&self) -> Child {
        Child::complete(
            candidate(CandKind::Done, [None, None]),
            Self::submit(self.answer(&self.picks)),
        )
    }

    /// The options a `ChooseMode` sub-point lists. A card name decision
    /// lists the names after the letters picked so far, or the next letters
    /// when those names do not fit `MAX_CANDIDATES`.
    fn choices(&self, options: &[String]) -> Vec<OptionChoice> {
        match self.options {
            Options::CardNames => name_choices(options, &self.name_prefix, MAX_CANDIDATES),
            Options::Modes | Options::Colors | Options::CreatureTypes => (0..options.len())
                .filter_map(|index| u32::try_from(index).ok())
                .map(OptionChoice::Index)
                .collect(),
        }
    }

    /// A pick of the next letter of a card name. The candidate's `index` is
    /// the letter's Unicode scalar value.
    fn letter_child(&self, letter: char) -> Child {
        let mut next = self.clone();
        next.name_prefix.push(letter);
        Child::build(
            with_index(
                candidate(CandKind::NameCardLetter, [None, None]),
                u32::from(letter),
            ),
            Build::Answer(next),
        )
    }

    fn option_candidate(&self, ctx: &Ctx, options: &[String], index: u32) -> Candidate {
        let name = options
            .get(index as usize)
            .map(String::as_str)
            .unwrap_or_default();
        match self.options {
            Options::Modes => {
                let mut picked = with_index(candidate(CandKind::Mode, [None, None]), index);
                if let Some(decision) = &ctx.state.pending_decision {
                    picked.values.part = option_part(ctx.tables, ctx.state, decision, name, index);
                }
                picked
            }
            Options::Colors => {
                let color = Color::ALL
                    .iter()
                    .find(|color| format!("{color:?}") == name)
                    .map_or(0, |color| u32::from(color.code()));
                with_index(candidate(CandKind::Color, [None, None]), color)
            }
            Options::CardNames => {
                let mut named = candidate(CandKind::NameCard, [None, None]);
                named.card = Some(ctx.tables.cards.id(name).unwrap_or(CardId::UNKNOWN));
                named
            }
            Options::CreatureTypes => {
                let mut typed = candidate(CandKind::CreatureType, [None, None]);
                typed.card = Some(
                    ctx.tables
                        .cards
                        .creature_type(name)
                        .unwrap_or(CardId::UNKNOWN),
                );
                typed
            }
        }
    }

    /// A candidate for an object or player the decision lists. A card
    /// outside the game, such as one a wish takes from the sideboard, has
    /// no handle, so its candidate names the card rather than an object.
    fn object_candidate(&self, ctx: &Ctx, target: &SpellTarget) -> Result<Candidate, EnvFault> {
        let kind = self.kind();
        let (object_kind, player_kind) = if self.targets {
            (CandKind::TargetObject, CandKind::TargetPlayer)
        } else {
            (CandKind::ChooseObject, CandKind::ChoosePlayer)
        };
        match target {
            SpellTarget::Player(_) => Ok(candidate(
                player_kind,
                [Some(ctx.target(target, kind)?), None],
            )),
            SpellTarget::Object(id) if is_outside_the_game(ctx, *id) => {
                let card = ctx.state.objects.get(id).map_or(CardId::UNKNOWN, |card| {
                    crate::view::card_id(ctx.tables, card)
                });
                let mut named = candidate(object_kind, [None, None]);
                named.card = Some(card);
                Ok(named)
            }
            SpellTarget::Object(_) => Ok(candidate(
                object_kind,
                [Some(ctx.target(target, kind)?), None],
            )),
        }
    }

    fn expand(&self, ctx: &Ctx) -> Result<Expansion, EnvFault> {
        let kind = self.kind();
        let mut children = vec![];
        match &self.kind {
            EngineKind::YesNo => {
                children.push(Child::complete(
                    candidate(CandKind::Yes, [None, None]),
                    Self::submit(DecisionAnswer::YesNo(true)),
                ));
                children.push(Child::complete(
                    candidate(CandKind::No, [None, None]),
                    Self::submit(DecisionAnswer::YesNo(false)),
                ));
            }
            EngineKind::ChooseNumber { min, max } => {
                for number in *min..=*max {
                    children.push(Child::complete(
                        with_index(candidate(CandKind::Number, [None, None]), number),
                        Self::submit(DecisionAnswer::Number(number)),
                    ));
                }
            }
            EngineKind::ChooseMode { min, max, options } => {
                let last = self.picks.iter().rev().find_map(|pick| match pick {
                    Pick::Index(index) => Some(*index),
                    _ => None,
                });
                let max = *max as usize;
                for choice in self.choices(options) {
                    let index = match choice {
                        OptionChoice::Index(index) => index,
                        OptionChoice::Letter(letter) => {
                            children.push(self.letter_child(letter));
                            continue;
                        }
                    };
                    if last.is_some_and(|last| index <= last) || self.picks.len() >= max {
                        continue;
                    }
                    let option = self.option_candidate(ctx, options, index);
                    children.push(self.pick_child(option, Pick::Index(index), max));
                }
                if may_stop(self.picks.len(), *min, max) {
                    children.push(self.stop_child());
                }
            }
            EngineKind::ChooseObjects {
                min,
                max,
                legal,
                allow_repeats,
                ..
            } => {
                let chosen: Vec<&SpellTarget> = self
                    .picks
                    .iter()
                    .filter_map(|pick| match pick {
                        Pick::Target(target) => Some(target),
                        _ => None,
                    })
                    .collect();
                let max = *max as usize;
                let last = chosen.last().map(|target| ctx.order_key(target));
                let remaining = |key| {
                    legal
                        .iter()
                        .filter(|target| ctx.order_key(target) > key)
                        .count()
                };
                for target in legal {
                    if chosen.len() >= max {
                        break;
                    }
                    let key = ctx.order_key(target);
                    let allowed = if self.targets && max <= ORDERED_TARGETS {
                        *allow_repeats || !chosen.contains(&target)
                    } else {
                        let ascending =
                            last.is_none_or(|last| key > last || (*allow_repeats && key == last));
                        let fills =
                            *allow_repeats || chosen.len() + 1 + remaining(key) >= *min as usize;
                        ascending && fills
                    };
                    if !allowed {
                        continue;
                    }
                    let object = self.object_candidate(ctx, target)?;
                    children.push(self.pick_child(object, Pick::Target(target.clone()), max));
                }
                if may_stop(chosen.len(), *min, max) {
                    children.push(self.stop_child());
                }
            }
            EngineKind::OrderObjects { objects } => {
                let placed: Vec<ObjectId> = self
                    .picks
                    .iter()
                    .filter_map(|pick| match pick {
                        Pick::Object(object) => Some(*object),
                        _ => None,
                    })
                    .collect();
                for object in objects.iter().filter(|object| !placed.contains(object)) {
                    let next = candidate(
                        CandKind::OrderNext,
                        [Some(ctx.object(*object, kind)?), None],
                    );
                    children.push(self.pick_child(next, Pick::Object(*object), objects.len()));
                }
            }
        }
        Ok(Expansion { kind, children })
    }
}

/// A card in a sideboard, which an effect such as a wish can bring into the
/// game (CR 400.11).
fn is_outside_the_game(ctx: &Ctx, id: ObjectId) -> bool {
    ctx.state
        .find_zone(id)
        .is_none_or(|(zone, _)| zone == ZoneType::None)
        && ctx
            .state
            .player_zones
            .values()
            .any(|zones| zones.sideboard.contains(&id))
}

pub(super) fn expand(ctx: &Ctx, build: &AnswerBuild) -> Result<Expansion, EnvFault> {
    build.expand(ctx)
}
