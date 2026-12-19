use serde::{Deserialize, Serialize};

use crate::game::ability::AbilityCost;
use crate::game::card::{ObjectId, PlayerId};
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::effect::Effect;
use crate::game::replacement::{
    DamageReplacementId, PendingDamage, PendingZoneChange, ReplacementId,
};
use crate::game::stack::SpellTarget;

use super::tracking::ZoneStay;

/// A decision the game waits on before it continues. The continuation is
/// serializable so a game saved while a player decides resumes where it
/// stopped.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingDecision {
    pub player_id: PlayerId,
    pub kind: DecisionKind,
    pub prompt: String,
    pub continuation: Continuation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionKind {
    YesNo,
    ChooseObjects {
        min: u32,
        max: u32,
        /// Players and objects in any zone. An object in a hidden zone is
        /// identified only when `reveal_hidden` is set.
        legal: Vec<SpellTarget>,
        reveal_hidden: bool,
        allow_repeats: bool,
    },
    ChooseNumber {
        min: u32,
        max: u32,
    },
    ChooseMode {
        min: u32,
        max: u32,
        options: Vec<String>,
    },
    OrderObjects {
        objects: Vec<ObjectId>,
    },
}

/// The answer a player sends for the pending decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionAnswer {
    YesNo(bool),
    Objects(Vec<SpellTarget>),
    Number(u32),
    Modes(Vec<u32>),
    Order(Vec<ObjectId>),
}

impl From<bool> for DecisionAnswer {
    fn from(yes: bool) -> Self {
        Self::YesNo(yes)
    }
}

/// What a resolving spell or ability knows about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionContext {
    pub controller: PlayerId,
    pub source_id: ObjectId,
    /// By target index. `None` for a target that is no longer legal.
    pub targets: Vec<Option<SpellTarget>>,
    pub x: u32,
    /// CR 113.7a, 400.7: the object the source was as the spell or ability
    /// went on the stack. A resolution that did not come from the stack
    /// has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_stay: Option<ZoneStay>,
}

/// The work that resumes after a decision is answered. `remaining` is a
/// stack: the last effect resolves next.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Continuation {
    pub context: ResolutionContext,
    pub remaining: Vec<Effect>,
    pub completion: ResolutionCompletion,
    pub answer: AnswerContinuation,
}

impl Continuation {
    pub fn new(
        context: ResolutionContext,
        remaining: Vec<Effect>,
        completion: ResolutionCompletion,
        answer: AnswerContinuation,
    ) -> Self {
        Self {
            context,
            remaining,
            completion,
            answer,
        }
    }

    /// A continuation with no effect work. Used for choices that only
    /// change how an object enters or put a trigger on the stack.
    pub fn after(answer: AnswerContinuation) -> Self {
        Self {
            context: ResolutionContext::default(),
            remaining: vec![],
            completion: ResolutionCompletion::Nothing,
            answer,
        }
    }

    pub fn effects(
        context: ResolutionContext,
        remaining: Vec<Effect>,
        completion: ResolutionCompletion,
    ) -> Self {
        Self::new(context, remaining, completion, AnswerContinuation::Continue)
    }

    /// Takes the work of `resolution`, which goes on once this answer is
    /// handled. The answer is kept.
    pub fn carry(&mut self, resolution: Continuation) {
        self.context = resolution.context;
        self.remaining = resolution.remaining;
        self.completion = resolution.completion;
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResolutionCompletion {
    #[default]
    Nothing,
    /// CR 608.2n: a non-permanent spell goes to its owner's graveyard after
    /// it finishes resolving.
    SendToGraveyard(ObjectId),
    /// CR 514.2, 514.3a: the cleanup step goes on after a discard that
    /// waited on a replacement choice.
    CleanupDiscard,
    /// CR 702.88a: a spell with rebound that was cast from its owner's
    /// hand is exiled in place of going to the graveyard as it resolves.
    Rebound(ObjectId),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum AnswerContinuation {
    /// The answer was only collected; resume the remaining effects.
    #[default]
    Continue,
    /// Resolve the branch the answer selected before the remaining effects.
    YesNo {
        yes: Vec<Effect>,
        no: Vec<Effect>,
    },
    /// Move the chosen cards from `player_id`'s hand to the graveyard. When
    /// several players discard, `remaining_players` gets the same choice.
    Discard {
        player_id: PlayerId,
        count: u32,
        remaining_players: Vec<PlayerId>,
    },
    /// Resolve the effects at the chosen indexes before the remaining
    /// effects.
    ChooseOptions {
        options: Vec<Effect>,
    },
    /// Put the trigger at this index on the stack with the chosen targets.
    TriggerTargets {
        trigger_index: usize,
    },
    /// CR 603.3b: the deciding player's pending abilities go on the stack
    /// in the order of their sources in the answer.
    TriggerOrder,
    /// CR 603.3b: the chosen option is the ability of the deciding player
    /// that goes on the stack next after the first `placed` of their
    /// abilities. Option N is their ability at place `placed + N`.
    TriggerFirst {
        placed: usize,
    },
    /// CR 700.2b: the trigger at this index has the chosen modes.
    TriggerModes {
        trigger_index: usize,
    },
    /// CR 614.12a: yes pays `costs` and enters with `tapped`; no enters
    /// tapped without paying. `then` resumes the effect that made the
    /// permanent. `back_face_up` turns a modal double-faced card that waits
    /// in the hand over to its land face as it enters (CR 712.12).
    EnterBattlefield {
        object_id: ObjectId,
        tapped: bool,
        costs: Vec<AbilityCost>,
        then: Option<Box<Continuation>>,
        #[serde(default)]
        back_face_up: bool,
    },
    /// CR 510.1c: the attacking player divides the combat damage of
    /// `attacker` among its blockers. Each chosen entry is one point of
    /// damage.
    CombatDamage {
        attacker: ObjectId,
    },
    /// CR 704.5j: the chosen legendary permanent stays. The other choices
    /// go to their owners' graveyards.
    LegendRule,
    /// CR 514.1: the active player discards the chosen cards, then the
    /// cleanup step goes on.
    CleanupDiscard,
    Extended(ExtendedAnswer),
    /// CR 616.1: the chosen replacement effect applies to `change`.
    /// `options` holds the effects in the order of the decision's options.
    ZoneReplacement {
        change: PendingZoneChange,
        options: Vec<ReplacementId>,
    },
    /// CR 616.1: the chosen replacement or prevention effect applies to
    /// `damage`. `options` holds the effects in the order of the
    /// decision's options.
    DamageReplacement {
        damage: PendingDamage,
        options: Vec<DamageReplacementId>,
    },
}
