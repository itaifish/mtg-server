//! The declarations of attackers (CR 508.1) and blockers (CR 509.1). Each
//! attacker or block is one pick, in the order of the acting seat's
//! handles, so one set of creatures has one path.

use mtg_bots_contract::vocab::{CandKind, DecisionKind};
use mtg_engine::action::GameAction;
use mtg_engine::engine::legal_actions::BlockOption;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::{AttackTarget, AttackerInfo, BlockerInfo};

use super::{candidate, Build, Child, Ctx, Expansion};
use crate::fault::EnvFault;

#[derive(Debug, Clone)]
pub(crate) struct AttackBuild {
    attackers: Vec<ObjectId>,
    targets: Vec<AttackTarget>,
    /// CR 508.1d: false when a creature must attack, so declaring no
    /// attackers is not allowed.
    may_pass: bool,
    chosen: Vec<AttackerInfo>,
    /// The attacker whose target the next sub-point picks.
    awaiting: Option<ObjectId>,
}

fn key(ctx: &Ctx, object: ObjectId) -> (u8, u32) {
    ctx.order_key(&SpellTarget::Object(object))
}

impl AttackBuild {
    pub(crate) fn new(
        attackers: Vec<ObjectId>,
        targets: Vec<AttackTarget>,
        may_pass: bool,
    ) -> Self {
        Self {
            attackers,
            targets,
            may_pass,
            chosen: vec![],
            awaiting: None,
        }
    }

    fn with_attacker(&self, object: ObjectId, target: AttackTarget) -> Self {
        let mut next = self.clone();
        next.chosen.push(AttackerInfo {
            object_id: object,
            target,
        });
        next.awaiting = None;
        next
    }

    fn declaration(&self) -> Vec<GameAction> {
        if self.chosen.is_empty() {
            return vec![GameAction::PassPriority];
        }
        vec![GameAction::DeclareAttackers {
            attackers: self.chosen.clone(),
        }]
    }

    fn target_candidate(
        ctx: &Ctx,
        target: &AttackTarget,
        attacker: ObjectId,
    ) -> Result<mtg_bots_contract::view::Candidate, EnvFault> {
        let kind = DecisionKind::AttackTarget;
        let attacker = Some(ctx.object(attacker, kind)?);
        Ok(match target {
            AttackTarget::Player(player_id) => candidate(
                CandKind::AttackTargetPlayer,
                [
                    Some(ctx.target(&SpellTarget::Player(player_id.clone()), kind)?),
                    attacker,
                ],
            ),
            AttackTarget::Planeswalker(object) | AttackTarget::Battle(object) => candidate(
                CandKind::AttackTargetObject,
                [Some(ctx.object(*object, kind)?), attacker],
            ),
        })
    }

    /// Whether `Done` is one of the candidates, which completes the build.
    pub(super) fn may_stop(&self) -> bool {
        self.awaiting.is_none() && (self.may_pass || !self.chosen.is_empty())
    }

    fn expand(&self, ctx: &Ctx) -> Result<Expansion, EnvFault> {
        if let Some(attacker) = self.awaiting {
            let mut children = vec![];
            for target in &self.targets {
                children.push(Child::build(
                    Self::target_candidate(ctx, target, attacker)?,
                    Build::Attack(self.with_attacker(attacker, target.clone())),
                ));
            }
            return Ok(Expansion {
                kind: DecisionKind::AttackTarget,
                children,
            });
        }
        let kind = DecisionKind::Attacker;
        let last = self.chosen.last().map(|info| key(ctx, info.object_id));
        let mut children = vec![];
        for attacker in &self.attackers {
            if last.is_some_and(|last| key(ctx, *attacker) <= last) {
                continue;
            }
            let pick = candidate(CandKind::Attack, [Some(ctx.object(*attacker, kind)?), None]);
            let next = match self.targets.as_slice() {
                [only] => self.with_attacker(*attacker, only.clone()),
                _ => Self {
                    awaiting: Some(*attacker),
                    ..self.clone()
                },
            };
            children.push(Child::build(pick, Build::Attack(next)));
        }
        if self.may_stop() {
            children.push(Child::complete(
                candidate(CandKind::Done, [None, None]),
                self.declaration(),
            ));
        }
        Ok(Expansion { kind, children })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct BlockBuild {
    options: Vec<BlockOption>,
    chosen: Vec<BlockerInfo>,
}

impl BlockBuild {
    pub(crate) fn new(options: Vec<BlockOption>) -> Self {
        Self {
            options,
            chosen: vec![],
        }
    }

    fn blockers_of(&self, attacker: ObjectId) -> usize {
        self.chosen
            .iter()
            .filter(|blocker| blocker.blocking == attacker)
            .count()
    }

    /// CR 509.1b: every blocked attacker has at least its minimum number
    /// of blockers, such as two for an attacker with menace.
    fn is_legal(&self) -> bool {
        self.options.iter().all(|option| {
            let count = self.blockers_of(option.attacker);
            count == 0 || count >= option.minimum_blockers
        })
    }

    /// Whether `NoBlock` is one of the candidates, which completes the build.
    pub(super) fn may_stop(&self) -> bool {
        self.is_legal()
    }

    /// Whether picks of blockers after `after` can make the declaration
    /// legal, each blocker blocking one attacker.
    fn can_finish(&self, ctx: &Ctx, after: Option<(u8, u32)>) -> bool {
        if self.is_legal() {
            return true;
        }
        let mut free: Vec<ObjectId> = self
            .options
            .iter()
            .flat_map(|option| option.blockers.iter().copied())
            .filter(|blocker| after.is_none_or(|after| key(ctx, *blocker) > after))
            .filter(|blocker| {
                !self
                    .chosen
                    .iter()
                    .any(|chosen| chosen.object_id == *blocker)
            })
            .collect();
        free.sort_unstable();
        free.dedup();
        let mut needs: Vec<(ObjectId, usize)> = self
            .options
            .iter()
            .filter_map(|option| {
                let count = self.blockers_of(option.attacker);
                (count > 0 && count < option.minimum_blockers)
                    .then_some((option.attacker, option.minimum_blockers - count))
            })
            .collect();
        needs.sort_unstable();
        for (attacker, missing) in needs {
            let Some(option) = self
                .options
                .iter()
                .find(|option| option.attacker == attacker)
            else {
                return false;
            };
            let usable: Vec<ObjectId> = free
                .iter()
                .copied()
                .filter(|blocker| option.blockers.contains(blocker))
                .take(missing)
                .collect();
            if usable.len() < missing {
                return false;
            }
            free.retain(|blocker| !usable.contains(blocker));
        }
        true
    }

    fn expand(&self, ctx: &Ctx) -> Result<Expansion, EnvFault> {
        let kind = DecisionKind::Blocker;
        let last = self.chosen.last().map(|info| key(ctx, info.object_id));
        let mut children = vec![];
        let mut blockers: Vec<ObjectId> = self
            .options
            .iter()
            .flat_map(|option| option.blockers.iter().copied())
            .collect();
        blockers.sort_by_key(|blocker| key(ctx, *blocker));
        blockers.dedup();
        for blocker in blockers {
            let blocker_key = key(ctx, blocker);
            if last.is_some_and(|last| blocker_key <= last) {
                continue;
            }
            for option in self
                .options
                .iter()
                .filter(|option| option.blockers.contains(&blocker))
            {
                let mut next = self.clone();
                next.chosen.push(BlockerInfo {
                    object_id: blocker,
                    blocking: option.attacker,
                    removed: false,
                });
                if !next.can_finish(ctx, Some(blocker_key)) {
                    continue;
                }
                let pick = candidate(
                    CandKind::Block,
                    [
                        Some(ctx.object(blocker, kind)?),
                        Some(ctx.object(option.attacker, kind)?),
                    ],
                );
                children.push(Child::build(pick, Build::Block(next)));
            }
        }
        if self.may_stop() {
            children.push(Child::complete(
                candidate(CandKind::NoBlock, [None, None]),
                vec![GameAction::DeclareBlockers {
                    blockers: self.chosen.clone(),
                }],
            ));
        }
        Ok(Expansion { kind, children })
    }
}

pub(super) fn expand_attack(ctx: &Ctx, build: &AttackBuild) -> Result<Expansion, EnvFault> {
    build.expand(ctx)
}

pub(super) fn expand_block(ctx: &Ctx, build: &BlockBuild) -> Result<Expansion, EnvFault> {
    build.expand(ctx)
}

#[cfg(test)]
#[path = "combat_test.rs"]
mod tests;
