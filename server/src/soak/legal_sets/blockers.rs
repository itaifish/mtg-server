use std::iter;

use crate::engine::actions::combat::{declare_blockers, BlockOption};
use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::keyword::Keyword;
use crate::game::state::{AttackTarget, AttackerInfo, BlockerInfo, GameState};

use super::subject::of_object;
use super::trial::Scratch;
use super::{Disagreement, Mismatch, Tally};

const DECLARING: &str = "declaring blockers";
const NO_BLOCKERS: &str = "no blockers";
const ACCEPTED: &str = "accepted";

/// CR 506.2: the player the attacker attacks, the controller of the
/// planeswalker it attacks, or the protector of the battle it attacks.
fn defender(state: &GameState, target: &AttackTarget) -> Option<PlayerId> {
    match target {
        AttackTarget::Player(player) => Some(player.clone()),
        AttackTarget::Planeswalker(object_id) => state
            .objects
            .get(object_id)
            .map(|card| card.controller().clone()),
        AttackTarget::Battle(object_id) => state
            .objects
            .get(object_id)
            .and_then(|card| card.protector.clone()),
    }
}

/// CR 702.16f: an attacker with protection can't be blocked by a creature
/// that has the stated quality.
fn protected_from(state: &GameState, attacker: ObjectId, blocker: ObjectId) -> bool {
    state.is_protected_from(attacker, blocker)
}

/// CR 509.1a, 509.1b: whether `blocker` can block `attacker` alone, by
/// the rules of the cards in the pool. A "can't block" effect is not read
/// here, so a creature under one shows as `Mismatch::LegalBlockRefused`.
pub(super) fn may_block(
    state: &GameState,
    player: &str,
    blocker: ObjectId,
    attacker: &AttackerInfo,
) -> bool {
    let Some(card) = state.objects.get(&blocker) else {
        return false;
    };
    let Some(effective) = state.effective_card(blocker) else {
        return false;
    };
    let is_untapped_creature = state.battlefield.contains(&blocker)
        && card.controller() == player
        && effective.card_types.contains(&CardType::Creature)
        && !card.tapped;
    if !is_untapped_creature || defender(state, &attacker.target).as_deref() != Some(player) {
        return false;
    }
    let attacking = attacker.object_id;
    let flies = state.has_effective_keyword(attacking, &Keyword::Flying);
    // CR 702.9b
    let reaches = effective.has_keyword(&Keyword::Flying) || effective.has_keyword(&Keyword::Reach);
    let evaded = (flies && !reaches)
        || state.has_effective_keyword(attacking, &Keyword::Unblockable)
        || (effective.has_keyword(&Keyword::CanBlockOnlyFlyers) && !flies)
        || effective.has_keyword(&Keyword::CantBlock)
        // CR 701.54c
        || state.ring_stops_block(attacking, blocker)
        // CR 702.14c
        || state.landwalk_evades(attacking, player);
    !evaded && !protected_from(state, attacking, blocker)
}

struct Blocks<'a> {
    state: &'a GameState,
    player: &'a str,
    attackers: Vec<AttackerInfo>,
    /// Every object id, and an id no object has.
    candidates: Vec<ObjectId>,
}

impl Blocks<'_> {
    /// CR 509.1b, 702.111b: `blocker` with as many other creatures that may
    /// block the attacker as it needs. `None` when there are too few.
    fn declaration(&self, blocker: ObjectId, attacker: &AttackerInfo) -> Option<Vec<BlockerInfo>> {
        let needed = self.state.minimum_blockers(attacker.object_id);
        let helpers = self.candidates.iter().copied().filter(|other| {
            *other != blocker && may_block(self.state, self.player, *other, attacker)
        });
        let declared: Vec<BlockerInfo> = iter::once(blocker)
            .chain(helpers.take(needed.saturating_sub(1)))
            .map(|object_id| BlockerInfo {
                object_id,
                blocking: attacker.object_id,
                removed: false,
            })
            .collect();
        (declared.len() >= needed).then_some(declared)
    }

    fn disagreement(
        &self,
        mismatch: Mismatch,
        blocker: ObjectId,
        attacker: &AttackerInfo,
        answer: &str,
    ) -> Disagreement {
        Disagreement {
            mismatch,
            action: DECLARING.to_string(),
            subject: format!(
                "{} blocking {}",
                of_object(self.state, self.player, blocker),
                of_object(self.state, self.player, attacker.object_id)
            ),
            answer: answer.to_string(),
        }
    }
}

/// CR 509.1: the declaration of no blockers is accepted, each block that
/// the blocking rules allow is accepted, and every other object is refused
/// as a blocker of each attacker.
pub(super) fn check(
    state: &GameState,
    player: &str,
    options: &[BlockOption],
    tally: &mut Tally,
) -> Vec<Disagreement> {
    let Some(combat) = &state.combat else {
        return vec![];
    };
    let blocks = Blocks {
        state,
        player,
        attackers: combat.attackers.clone(),
        candidates: state
            .objects
            .keys()
            .copied()
            .chain([state.next_object_id])
            .collect(),
    };
    let mut found = vec![];
    if let Err(error) = declare_blockers(&mut state.clone(), player, vec![]) {
        found.push(Disagreement {
            mismatch: Mismatch::NoBlockersRefused,
            action: DECLARING.to_string(),
            subject: NO_BLOCKERS.to_string(),
            answer: error.to_string(),
        });
    }
    let mut scratch = Scratch::new(state);
    for attacker in &blocks.attackers {
        for &blocker in &blocks.candidates {
            tally.blocks += 1;
            let declaration = blocks.declaration(blocker, attacker);
            let expected = may_block(state, player, blocker, attacker) && declaration.is_some();
            let declared = declaration.unwrap_or_else(|| {
                vec![BlockerInfo {
                    object_id: blocker,
                    blocking: attacker.object_id,
                    removed: false,
                }]
            });
            let listed = listed_blockers(options, attacker.object_id).contains(&blocker);
            match declare_blockers(scratch.game(), player, declared) {
                Ok(()) => {
                    scratch.throw_away();
                    if !listed {
                        found.push(blocks.disagreement(
                            Mismatch::UnlistedBlockerAccepted,
                            blocker,
                            attacker,
                            ACCEPTED,
                        ));
                    }
                    if !expected {
                        found.push(blocks.disagreement(
                            Mismatch::IllegalBlockAccepted,
                            blocker,
                            attacker,
                            ACCEPTED,
                        ));
                    }
                }
                Err(error) if expected => found.push(blocks.disagreement(
                    Mismatch::LegalBlockRefused,
                    blocker,
                    attacker,
                    &error.to_string(),
                )),
                Err(_) => {}
            }
        }
    }
    found.extend(check_listed(&mut scratch, &blocks, options));
    found
}

fn listed_blockers(options: &[BlockOption], attacker: ObjectId) -> &[ObjectId] {
    options
        .iter()
        .find(|option| option.attacker == attacker)
        .map_or(&[], |option| option.blockers.as_slice())
}

/// CR 509.1b, 702.111b: each listed blocker blocks with as many other
/// listed blockers as the attacker needs, and the engine accepts it.
fn check_listed(
    scratch: &mut Scratch,
    blocks: &Blocks,
    options: &[BlockOption],
) -> Vec<Disagreement> {
    let mut found = vec![];
    for option in options {
        let Some(attacker) = blocks
            .attackers
            .iter()
            .find(|attacker| attacker.object_id == option.attacker)
        else {
            continue;
        };
        if option.blockers.len() < option.minimum_blockers {
            continue;
        }
        for &blocker in &option.blockers {
            let helpers = option
                .blockers
                .iter()
                .copied()
                .filter(|other| *other != blocker);
            let declared: Vec<BlockerInfo> = iter::once(blocker)
                .chain(helpers.take(option.minimum_blockers.saturating_sub(1)))
                .map(|object_id| BlockerInfo {
                    object_id,
                    blocking: option.attacker,
                    removed: false,
                })
                .collect();
            match declare_blockers(scratch.game(), blocks.player, declared) {
                Ok(()) => scratch.throw_away(),
                Err(error) => found.push(blocks.disagreement(
                    Mismatch::ListedBlockerRefused,
                    blocker,
                    attacker,
                    &error.to_string(),
                )),
            }
        }
    }
    found
}
