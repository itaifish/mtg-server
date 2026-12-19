//! The reference encoder: one `PublicView` and one `DecisionPoint` become one
//! `ObsRow`, as `encoder.md` describes. The environment calls `canonicalize`
//! on every decision point before it shows the point to a policy, so a
//! `CandidateIndex` means the same candidate to the environment, the encoder
//! and the trajectory.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::constants::{
    cand_num_slot, cat_slot, num_slot, CAND_NUM, CARD_CAPACITY, F_CAT, F_NUM, NO_REF,
    POSTERIOR_OTHER_SLOT,
};
use crate::error::ContractError;
use crate::ids::{CardId, DeckId};
use crate::tensors::{EncodedCandidate, ObsRow, Token, TokenIndex};
use crate::view::{Candidate, Combat, DecisionPoint, Handle, ObjectView, Place, PublicView, Ref};
use crate::vocab::{
    optional_code, CombatRole, RelativeSeat, Seat, SeatSlot, TokenType, Vocabulary,
};

const SELF_PLAYER: TokenIndex = TokenIndex(1);
const OPPONENT_PLAYER: TokenIndex = TokenIndex(2);
const FIRST_OBJECT: usize = 3;
const TRUE: f32 = 1.0;
const FALSE: f32 = 0.0;

fn flag(value: bool) -> f32 {
    if value {
        TRUE
    } else {
        FALSE
    }
}

/// A card id at or above `CARD_CAPACITY` has no embedding row, so it
/// encodes as `<unknown>`.
fn clamp_card(card: CardId) -> CardId {
    if usize::try_from(card.0).is_ok_and(|id| id < CARD_CAPACITY) {
        card
    } else {
        CardId::UNKNOWN
    }
}

fn card_code(card: CardId) -> i32 {
    i32::try_from(clamp_card(card).0).expect("CARD_CAPACITY fits an i32")
}

/// A token under construction. Numeric values are raw and divided by the
/// slot's scale as they are set.
struct Builder {
    cat: [i32; F_CAT],
    num: [f32; F_NUM],
}

impl Builder {
    fn new(token_type: TokenType) -> Self {
        let mut cat = [0; F_CAT];
        cat[cat_slot::TOKEN_TYPE] = i32::from(token_type.code());
        cat[cat_slot::LINK] = NO_REF;
        cat[cat_slot::LINK_SECOND] = NO_REF;
        Self {
            cat,
            num: [0.0; F_NUM],
        }
    }

    fn cat(&mut self, slot: usize, code: i32) -> &mut Self {
        self.cat[slot] = code;
        self
    }

    fn code<V: Vocabulary>(&mut self, slot: usize, value: V) -> &mut Self {
        self.cat(slot, i32::from(value.code()))
    }

    fn num(&mut self, slot: usize, raw: f32) -> &mut Self {
        self.num[slot] = raw / num_slot::SCALES[slot];
        self
    }

    fn finish(&self) -> Token {
        Token {
            cat: self.cat,
            num: self.num,
        }
    }
}

/// The token layout of one observation: the object tokens by handle and the
/// player tokens by seat, so references resolve to token indices.
struct Layout<'a> {
    view: &'a PublicView,
    objects: Vec<&'a ObjectView>,
    groups: BTreeMap<(u8, u8, CardId), u16>,
    object_index: HashMap<Handle, TokenIndex>,
}

fn object_refs(object: &ObjectView) -> Vec<Ref> {
    match &object.place {
        Place::Battlefield {
            attached_to,
            combat,
            ..
        } => {
            let combat = combat.map(|combat| match combat {
                Combat::Attacking(target) => target,
                Combat::Blocking { attacker } => Ref::Object(attacker),
            });
            attached_to
                .map(Ref::Object)
                .into_iter()
                .chain(combat)
                .collect()
        }
        Place::Stack { first_target, .. } => first_target.iter().copied().collect(),
        Place::Hand
        | Place::Library { .. }
        | Place::Graveyard
        | Place::Exile { .. }
        | Place::Command => vec![],
    }
}

/// A graveyard or face-up exile card joins a group when nothing in the
/// observation points at it and it has no counters and no linked effect.
fn groupable(object: &ObjectView, referenced: &HashSet<Handle>) -> bool {
    let zone_allows = matches!(
        object.place,
        Place::Graveyard | Place::Exile { face_down: false }
    );
    zone_allows
        && object.counters.is_empty()
        && !object.has_linked_effect
        && !referenced.contains(&object.handle)
}

impl<'a> Layout<'a> {
    fn new(view: &'a PublicView, point: &DecisionPoint) -> Result<Self, ContractError> {
        let mut seen = HashSet::new();
        if let Some(object) = view
            .objects
            .iter()
            .find(|object| !seen.insert(object.handle))
        {
            return Err(ContractError::DuplicateHandle {
                handle: object.handle.0,
            });
        }
        let candidate_refs = point
            .candidates
            .iter()
            .chain(&view.prefix)
            .flat_map(|candidate| candidate.refs)
            .flatten();
        let referenced: HashSet<Handle> = candidate_refs
            .chain(view.objects.iter().flat_map(object_refs))
            .filter_map(|reference| match reference {
                Ref::Object(handle) => Some(handle),
                Ref::Player(_) => None,
            })
            .collect();
        let relative = |seat| RelativeSeat::of(seat, view.seat).code();
        let (grouped, mut objects): (Vec<&ObjectView>, Vec<&ObjectView>) = view
            .objects
            .iter()
            .partition(|object| groupable(object, &referenced));
        objects.sort_by_key(|object| {
            (
                object.place.zone().code(),
                relative(object.controller),
                object.handle,
            )
        });
        let mut groups = BTreeMap::new();
        for object in grouped {
            *groups
                .entry((
                    object.place.zone().code(),
                    relative(object.owner),
                    object.card,
                ))
                .or_insert(0u16) += 1;
        }
        let object_index = objects
            .iter()
            .enumerate()
            .map(|(position, object)| {
                let index = u16::try_from(FIRST_OBJECT + position).map_err(|_| {
                    ContractError::TokenCount {
                        tokens: FIRST_OBJECT + position,
                    }
                })?;
                Ok((object.handle, TokenIndex(index)))
            })
            .collect::<Result<_, ContractError>>()?;
        Ok(Self {
            view,
            objects,
            groups,
            object_index,
        })
    }

    fn resolve(&self, reference: Ref) -> Result<TokenIndex, ContractError> {
        match reference {
            Ref::Player(seat) if seat == self.view.seat => Ok(SELF_PLAYER),
            Ref::Player(_) => Ok(OPPONENT_PLAYER),
            Ref::Object(handle) => self
                .object_index
                .get(&handle)
                .copied()
                .ok_or(ContractError::UnknownHandle { handle: handle.0 }),
        }
    }

    fn ref_code(&self, reference: Option<Ref>) -> Result<i32, ContractError> {
        Ok(TokenIndex::code(
            reference
                .map(|reference| self.resolve(reference))
                .transpose()?,
        ))
    }

    fn relative(&self, seat: Seat) -> RelativeSeat {
        RelativeSeat::of(seat, self.view.seat)
    }

    fn global(&self, point: &DecisionPoint) -> Token {
        let view = self.view;
        let mut token = Builder::new(TokenType::Global);
        token
            .code(cat_slot::PHASE, view.phase)
            .code(cat_slot::DECISION_KIND, point.kind)
            .code(cat_slot::PRIORITY, self.relative(view.priority))
            .code(cat_slot::ACTIVE_PLAYER, self.relative(view.active_player))
            .code(cat_slot::SEAT, SeatSlot::from(view.seat))
            .num(num_slot::TURN, f32::from(view.turn))
            .num(num_slot::TURNS_REMAINING, f32::from(view.turns_remaining));
        for belief in &view.opponent_posterior.beliefs {
            let slot = usize::from(belief.deck.0).min(POSTERIOR_OTHER_SLOT);
            token.num(num_slot::POSTERIOR + slot, belief.probability);
        }
        token.num(
            num_slot::POSTERIOR + POSTERIOR_OTHER_SLOT,
            view.opponent_posterior.other,
        );
        token.finish()
    }

    fn player(&self, seat: Seat) -> Token {
        let player = self.view.player(seat);
        let pool = player.mana_pool;
        let mut token = Builder::new(TokenType::Player);
        token
            .code(cat_slot::CONTROLLER, self.relative(seat))
            .num(num_slot::LIFE, player.life as f32)
            .num(num_slot::HAND_SIZE, f32::from(player.hand_size))
            .num(num_slot::LIBRARY_SIZE, f32::from(player.library_size))
            .num(num_slot::POOL_WHITE, f32::from(pool.white))
            .num(num_slot::POOL_BLUE, f32::from(pool.blue))
            .num(num_slot::POOL_BLACK, f32::from(pool.black))
            .num(num_slot::POOL_RED, f32::from(pool.red))
            .num(num_slot::POOL_GREEN, f32::from(pool.green))
            .num(num_slot::POOL_COLORLESS, f32::from(pool.colorless))
            .num(
                num_slot::SPELLS_CAST_THIS_TURN,
                f32::from(player.spells_cast_this_turn),
            )
            .num(
                num_slot::LANDS_PLAYED_THIS_TURN,
                f32::from(player.lands_played_this_turn),
            )
            .num(num_slot::POISON, f32::from(player.poison))
            .num(num_slot::ENERGY, f32::from(player.energy))
            .num(num_slot::MULLIGANS, f32::from(player.mulligans));
        token.finish()
    }

    fn object(&self, object: &ObjectView) -> Result<Token, ContractError> {
        let mut token = Builder::new(TokenType::Object);
        token
            .cat(cat_slot::CARD_ID, card_code(object.card))
            .code(cat_slot::ZONE, object.place.zone())
            .code(cat_slot::CONTROLLER, self.relative(object.controller))
            .code(cat_slot::OWNER, self.relative(object.owner))
            .cat(
                cat_slot::CHOSEN_COLOR,
                i32::from(optional_code(object.chosen_color)),
            )
            .num(num_slot::IS_TOKEN, flag(object.is_token))
            .num(num_slot::IS_LAND, flag(object.is_land))
            .num(
                num_slot::COUNTERS_PLUS_ONE,
                f32::from(object.counters.plus_one),
            )
            .num(
                num_slot::COUNTERS_MINUS_ONE,
                f32::from(object.counters.minus_one),
            )
            .num(
                num_slot::COUNTERS_LOYALTY,
                f32::from(object.counters.loyalty),
            )
            .num(num_slot::COUNTERS_OTHER, f32::from(object.counters.other));
        match &object.place {
            Place::Battlefield {
                tapped,
                summoning_sick,
                face_down,
                creature,
                attached_to,
                combat,
            } => {
                token
                    .num(num_slot::TAPPED, flag(*tapped))
                    .num(num_slot::SUMMONING_SICK, flag(*summoning_sick))
                    .num(num_slot::FACE_DOWN, flag(*face_down))
                    .num(num_slot::IS_CREATURE, flag(creature.is_some()))
                    .cat(cat_slot::LINK, self.ref_code(attached_to.map(Ref::Object))?);
                if let Some(creature) = creature {
                    token
                        .num(num_slot::POWER, creature.power as f32)
                        .num(num_slot::TOUGHNESS, creature.toughness as f32)
                        .num(num_slot::DAMAGE, creature.damage as f32);
                }
                if let Some(combat) = combat {
                    let (role, target) = match combat {
                        Combat::Attacking(target) => (CombatRole::Attacking, *target),
                        Combat::Blocking { attacker } => {
                            (CombatRole::Blocking, Ref::Object(*attacker))
                        }
                    };
                    token
                        .code(cat_slot::COMBAT, role)
                        .cat(cat_slot::LINK_SECOND, self.ref_code(Some(target))?);
                }
            }
            Place::Stack {
                kind,
                position,
                first_target,
            } => {
                token
                    .code(cat_slot::STACK_KIND, *kind)
                    .num(num_slot::STACK_POSITION, f32::from(*position))
                    .cat(cat_slot::LINK, self.ref_code(*first_target)?);
            }
            Place::Library { position } => {
                if let Some(position) = position {
                    token.num(num_slot::LIBRARY_POSITION, f32::from(*position));
                }
            }
            Place::Exile { face_down } => {
                token.num(num_slot::FACE_DOWN, flag(*face_down));
            }
            Place::Hand | Place::Graveyard | Place::Command => {}
        }
        Ok(token.finish())
    }

    fn group(&self, (zone, owner, card): (u8, u8, CardId), count: u16) -> Token {
        let mut token = Builder::new(TokenType::Group);
        token
            .cat(cat_slot::CARD_ID, card_code(card))
            .cat(cat_slot::ZONE, i32::from(zone))
            .cat(cat_slot::OWNER, i32::from(owner))
            .num(num_slot::COUNT, f32::from(count));
        token.finish()
    }

    fn prefix(&self, position: usize, pick: &Candidate) -> Result<Token, ContractError> {
        let mut token = Builder::new(TokenType::Prefix);
        token
            .code(cat_slot::CAND_KIND, pick.kind)
            .cat(cat_slot::CARD_ID, pick.card.map_or(0, card_code))
            .cat(cat_slot::LINK, self.ref_code(pick.refs[0])?)
            .cat(cat_slot::LINK_SECOND, self.ref_code(pick.refs[1])?)
            .num(num_slot::PREFIX_POSITION, position as f32)
            .num(num_slot::PREFIX_INDEX, pick.values.index as f32)
            .num(
                num_slot::PREFIX_ABILITY,
                pick.values
                    .ability
                    .map_or(0.0, |ability| f32::from(ability) + 1.0),
            );
        Ok(token.finish())
    }

    fn tokens(&self, point: &DecisionPoint) -> Result<Vec<Token>, ContractError> {
        let mut tokens = vec![
            self.global(point),
            self.player(self.view.seat),
            self.player(self.view.seat.opponent()),
        ];
        for object in &self.objects {
            tokens.push(self.object(object)?);
        }
        tokens.extend(
            self.groups
                .iter()
                .map(|(key, count)| self.group(*key, *count)),
        );
        for (position, pick) in self.view.prefix.iter().enumerate() {
            tokens.push(self.prefix(position, pick)?);
        }
        Ok(tokens)
    }

    fn candidate(&self, candidate: &Candidate) -> Result<EncodedCandidate, ContractError> {
        let values = candidate.values;
        let mut num = [0.0; CAND_NUM];
        let scaled = [
            (cand_num_slot::INDEX, values.index as f32),
            (cand_num_slot::INDEX_SCALED, values.index as f32),
            (cand_num_slot::MANA_VALUE, values.mana_value as f32),
            (cand_num_slot::LIFE_PAID, values.life_paid as f32),
            (
                cand_num_slot::ABILITY_INDEX,
                values
                    .ability
                    .map_or(0.0, |ability| f32::from(ability) + 1.0),
            ),
        ];
        for (slot, raw) in scaled {
            num[slot] = raw / cand_num_slot::SCALES[slot];
        }
        let refs = [
            self.resolve_optional(candidate.refs[0])?,
            self.resolve_optional(candidate.refs[1])?,
        ];
        Ok(EncodedCandidate {
            kind: candidate.kind,
            card: candidate.card.map(clamp_card),
            refs,
            num,
        })
    }

    fn resolve_optional(
        &self,
        reference: Option<Ref>,
    ) -> Result<Option<TokenIndex>, ContractError> {
        reference
            .map(|reference| self.resolve(reference))
            .transpose()
    }
}

/// Sorts the point's candidates into the canonical order of their
/// encodings. Two candidates that encode the same are one choice to the
/// policy, so the environment must merge them first.
pub fn canonicalize(view: &PublicView, point: &mut DecisionPoint) -> Result<(), ContractError> {
    let layout = Layout::new(view, point)?;
    let encoded: Vec<EncodedCandidate> = point
        .candidates
        .iter()
        .map(|candidate| layout.candidate(candidate))
        .collect::<Result<_, _>>()?;
    let mut order: Vec<usize> = (0..encoded.len()).collect();
    order.sort_by(|left, right| encoded[*left].canonical_cmp(&encoded[*right]));
    if let Some(pair) = order
        .windows(2)
        .find(|pair| encoded[pair[0]].canonical_cmp(&encoded[pair[1]]).is_eq())
    {
        return Err(ContractError::DuplicateCandidate {
            first: pair[0],
            second: pair[1],
        });
    }
    let mut candidates: Vec<Option<Candidate>> = point.candidates.drain(..).map(Some).collect();
    point.candidates = order
        .into_iter()
        .map(|index| candidates[index].take().expect("each index appears once"))
        .collect();
    Ok(())
}

/// Encodes one decision for the acting seat, whose deck is `deck`. The
/// point must be canonical. A view that needs more than `MAX_TOKENS` tokens
/// or a point with more than `MAX_CANDIDATES` candidates fails, and the
/// actor aborts the game and counts it.
pub fn encode(
    view: &PublicView,
    point: &DecisionPoint,
    deck: DeckId,
) -> Result<ObsRow, ContractError> {
    let layout = Layout::new(view, point)?;
    let candidates = point
        .candidates
        .iter()
        .map(|candidate| layout.candidate(candidate))
        .collect::<Result<_, _>>()?;
    ObsRow::new(deck, layout.tokens(point)?, candidates)
}
