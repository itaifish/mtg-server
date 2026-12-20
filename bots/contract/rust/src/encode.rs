//! The reference encoder: one `PublicView` and one `DecisionPoint` become one
//! `ObsRow`, as `encoder.md` describes. The environment calls `canonicalize`
//! on every decision point before it shows the point to a policy, so a
//! `CandidateIndex` means the same candidate to the environment, the encoder
//! and the trajectory.

use std::collections::{HashMap, HashSet};
use std::mem::take;

use crate::constants::{
    cand_num_slot, cat_slot, num_slot, CAND_NUM, CARD_CAPACITY, F_CAT, F_NUM, LIST_MAX_TOKENS,
    MAX_TOKENS, NO_REF,
};
use crate::error::ContractError;
use crate::ids::CardId;
use crate::lists::{DeckEntry, Remaining};
use crate::tensors::{EncodedCandidate, ObsRow, Token, TokenIndex};
use crate::view::{Candidate, Combat, DecisionPoint, Handle, ObjectView, Place, PublicView, Ref};
use crate::vocab::{
    optional_code, CombatRole, RelativeSeat, Seat, SeatSlot, TokenType, Vocabulary, Zone,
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

/// The sort key of a group token: zone, owner, card, then every slot of the
/// token, with numbers by their bits.
type GroupKey = (u8, u8, CardId, Vec<i32>, Vec<u32>);

/// The zones whose unreferenced tokens drop first when the state does not
/// fit, from the first to drop to the last. Within a zone, groups drop before
/// objects, and the last in token order drops first.
const DROP_ORDER: [Zone; 7] = [
    Zone::Library,
    Zone::Exile,
    Zone::Graveyard,
    Zone::Command,
    Zone::Hand,
    Zone::Battlefield,
    Zone::Stack,
];

/// The global token and the two player tokens.
const FIXED_TOKENS: usize = 3;

/// How references become token slots. Grouping compares tokens before the
/// object tokens have indices, so it names a referenced object by its
/// handle, which is as unique as its index will be.
enum Links {
    ByHandle,
    ByIndex(HashMap<Handle, TokenIndex>),
}

/// A code for `Links::ByHandle` that no index or `NO_REF` can equal.
fn handle_code(handle: Handle) -> i32 {
    -2 - i32::try_from(handle.0).unwrap_or(i32::MAX - 2)
}

/// Objects that encode as one group token.
struct Group<'a> {
    members: Vec<&'a ObjectView>,
}

/// The token layout of one observation: which objects get object tokens,
/// which share group tokens, and which the overflow policy drops, with the
/// object tokens by handle so references resolve to token indices.
struct Layout<'a> {
    view: &'a PublicView,
    objects: Vec<&'a ObjectView>,
    groups: Vec<Group<'a>>,
    links: Links,
    revealed: Vec<(CardId, u16)>,
    dropped: usize,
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

/// How an unreferenced object with no counters and no linked effect joins
/// a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grouping {
    /// With every object that encodes the same anywhere in its zone: a
    /// graveyard card, a face-up exile card, a face-up battlefield token that
    /// is neither attached nor in combat, and a library card the seat sees
    /// with no known position.
    Zone,
    /// With the stack objects directly above and below it that encode the
    /// same apart from `stack_position`, such as the copies storm makes.
    StackRun,
}

fn grouping(object: &ObjectView, referenced: &HashSet<Handle>) -> Option<Grouping> {
    let free = object.counters.is_empty()
        && !object.has_linked_effect
        && !referenced.contains(&object.handle);
    if !free {
        return None;
    }
    match object.place {
        Place::Graveyard
        | Place::Exile { face_down: false }
        | Place::Library { position: None } => Some(Grouping::Zone),
        Place::Battlefield {
            face_down: false,
            attached_to: None,
            combat: None,
            ..
        } => object.is_token.then_some(Grouping::Zone),
        Place::Stack { .. } => Some(Grouping::StackRun),
        _ => None,
    }
}

fn stack_position(object: &ObjectView) -> Option<u16> {
    match object.place {
        Place::Stack { position, .. } => Some(position),
        _ => None,
    }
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
        let mut objects: Vec<&ObjectView> = view.objects.iter().collect();
        objects.sort_by_key(|object| {
            (
                object.place.zone().code(),
                relative(object.controller),
                object.handle,
            )
        });
        let mut layout = Self {
            view,
            objects: vec![],
            groups: vec![],
            links: Links::ByHandle,
            revealed: view.opponent_revealed.entries().collect(),
            dropped: 0,
        };
        layout.form_groups(objects, &referenced)?;
        layout.fit(&referenced)?;
        let index = |position: usize| {
            u16::try_from(FIRST_OBJECT + position)
                .map(TokenIndex)
                .map_err(|_| ContractError::TokenCount {
                    tokens: FIRST_OBJECT + position,
                })
        };
        let mut object_index = HashMap::new();
        for (position, object) in layout.objects.iter().enumerate() {
            object_index.insert(object.handle, index(position)?);
        }
        let first_group = layout.objects.len();
        for (position, group) in layout.groups.iter().enumerate() {
            let group_index = index(first_group + position)?;
            for member in &group.members {
                object_index.insert(member.handle, group_index);
            }
        }
        layout.links = Links::ByIndex(object_index);
        Ok(layout)
    }

    /// Splits the sorted objects into object tokens and groups. A zone group
    /// of one is a group token with count 1, and a stack run of one is an
    /// object token.
    fn form_groups(
        &mut self,
        sorted: Vec<&'a ObjectView>,
        referenced: &HashSet<Handle>,
    ) -> Result<(), ContractError> {
        let mut zone_groups: Vec<(Token, Group<'a>)> = vec![];
        let mut stack_runs: Vec<(Token, Group<'a>)> = vec![];
        let mut stack: Vec<&'a ObjectView> = sorted
            .iter()
            .copied()
            .filter(|object| grouping(object, referenced) == Some(Grouping::StackRun))
            .collect();
        stack.sort_by_key(|object| stack_position(object));
        for object in stack {
            let token = self.run_member(object)?;
            let adjacent = stack_runs.last().is_some_and(|(last, run)| {
                *last == token
                    && run
                        .members
                        .last()
                        .and_then(|member| stack_position(member))
                        .zip(stack_position(object))
                        .is_some_and(|(above, below)| above + 1 == below)
            });
            match stack_runs.last_mut() {
                Some((_, run)) if adjacent => run.members.push(object),
                _ => stack_runs.push((
                    token,
                    Group {
                        members: vec![object],
                    },
                )),
            }
        }
        let in_runs: HashSet<Handle> = stack_runs
            .iter()
            .filter(|(_, run)| run.members.len() > 1)
            .flat_map(|(_, run)| run.members.iter().map(|member| member.handle))
            .collect();
        for object in &sorted {
            if grouping(object, referenced) != Some(Grouping::Zone) {
                continue;
            }
            let token = self.group_member(object)?;
            match zone_groups.iter_mut().find(|(known, _)| *known == token) {
                Some((_, group)) => group.members.push(object),
                None => zone_groups.push((
                    token,
                    Group {
                        members: vec![object],
                    },
                )),
            }
        }
        let in_groups: HashSet<Handle> = zone_groups
            .iter()
            .flat_map(|(_, group)| group.members.iter().map(|member| member.handle))
            .collect();
        self.objects = sorted
            .into_iter()
            .filter(|object| {
                !in_runs.contains(&object.handle) && !in_groups.contains(&object.handle)
            })
            .collect();
        let mut groups: Vec<(GroupKey, Group<'a>)> = zone_groups
            .into_iter()
            .chain(
                stack_runs
                    .into_iter()
                    .filter(|(_, run)| run.members.len() > 1),
            )
            .map(|(token, group)| (self.group_key(&token, group.members[0]), group))
            .collect();
        groups.sort_by(|left, right| left.0.cmp(&right.0));
        self.groups = groups.into_iter().map(|(_, group)| group).collect();
        Ok(())
    }

    fn group_key(&self, token: &Token, first: &ObjectView) -> GroupKey {
        (
            first.place.zone().code(),
            self.relative(first.owner).code(),
            first.card,
            token.cat.to_vec(),
            token.num.iter().map(|value| value.to_bits()).collect(),
        )
    }

    /// The token a stack object encodes to, with `stack_position` cleared so
    /// a run compares equal.
    fn run_member(&self, object: &ObjectView) -> Result<Token, ContractError> {
        let mut token = self.object(object)?;
        token.num[num_slot::STACK_POSITION] = 0.0;
        Ok(token)
    }

    /// Drops unreferenced tokens in `DROP_ORDER` until the observation fits
    /// `MAX_TOKENS`. Revealed cards past `LIST_MAX_TOKENS` drop first, the
    /// highest card ids first.
    fn fit(&mut self, referenced: &HashSet<Handle>) -> Result<(), ContractError> {
        if self.revealed.len() > LIST_MAX_TOKENS {
            self.dropped += self.revealed.len() - LIST_MAX_TOKENS;
            self.revealed.truncate(LIST_MAX_TOKENS);
        }
        let fixed = FIXED_TOKENS
            + self.view.prefix.len()
            + self.view.own_list.entries().len()
            + self.revealed.len();
        let budget = MAX_TOKENS.saturating_sub(fixed);
        for zone in DROP_ORDER {
            while self.objects.len() + self.groups.len() > budget {
                if let Some(position) = self
                    .groups
                    .iter()
                    .rposition(|group| group.members[0].place.zone() == zone)
                {
                    self.dropped += self.groups.remove(position).members.len();
                } else if let Some(position) = self.objects.iter().rposition(|object| {
                    object.place.zone() == zone && !referenced.contains(&object.handle)
                }) {
                    self.objects.remove(position);
                    self.dropped += 1;
                } else {
                    break;
                }
            }
        }
        if self.objects.len() + self.groups.len() > budget {
            self.fold_identical()?;
        }
        let state = self.objects.len() + self.groups.len();
        if state > budget {
            return Err(ContractError::StateTokenCount {
                tokens: fixed + state,
                max: MAX_TOKENS,
            });
        }
        Ok(())
    }

    /// Folds referenced objects that encode the same into one group token
    /// each, when the view still does not fit once every unreferenced token
    /// is dropped. The policy cannot tell such objects apart, so a reference
    /// to any of them reads the group token, and two candidates that differ
    /// only in which of them they name encode the same. The environment
    /// merges those candidates before it shows the point. An object with
    /// counters or a linked effect never folds.
    fn fold_identical(&mut self) -> Result<(), ContractError> {
        let mut folds: Vec<(Token, Group<'a>)> = vec![];
        for object in &self.objects {
            if !object.counters.is_empty() || object.has_linked_effect {
                continue;
            }
            let token = self.group_member(object)?;
            match folds.iter_mut().find(|(known, _)| *known == token) {
                Some((_, group)) => group.members.push(object),
                None => folds.push((
                    token,
                    Group {
                        members: vec![object],
                    },
                )),
            }
        }
        let folded: Vec<Group<'a>> = folds
            .into_iter()
            .map(|(_, group)| group)
            .filter(|group| group.members.len() > 1)
            .collect();
        if folded.is_empty() {
            return Ok(());
        }
        let members: HashSet<Handle> = folded
            .iter()
            .flat_map(|group| group.members.iter().map(|member| member.handle))
            .collect();
        self.objects
            .retain(|object| !members.contains(&object.handle));
        let all: Vec<Group<'a>> = take(&mut self.groups).into_iter().chain(folded).collect();
        let mut groups: Vec<(GroupKey, Group<'a>)> = all
            .into_iter()
            .map(|group| {
                let token = self.group_member(group.members[0])?;
                Ok((self.group_key(&token, group.members[0]), group))
            })
            .collect::<Result<_, ContractError>>()?;
        groups.sort_by(|left, right| left.0.cmp(&right.0));
        self.groups = groups.into_iter().map(|(_, group)| group).collect();
        Ok(())
    }

    /// The group token one grouped object encodes to, before its count. A
    /// battlefield token keeps every object slot. A graveyard or exile card
    /// keeps its card, zone and owner.
    fn group_member(&self, object: &ObjectView) -> Result<Token, ContractError> {
        let mut token = if matches!(
            object.place,
            Place::Battlefield { .. } | Place::Library { .. } | Place::Stack { .. }
        ) {
            let mut token = self.object(object)?;
            token.cat[cat_slot::TOKEN_TYPE] = i32::from(TokenType::Group.code());
            token
        } else {
            let mut token = Builder::new(TokenType::Group);
            token
                .cat(cat_slot::CARD_ID, card_code(object.card))
                .code(cat_slot::ZONE, object.place.zone())
                .code(cat_slot::OWNER, self.relative(object.owner));
            token.finish()
        };
        token.num[num_slot::COUNT] = 0.0;
        Ok(token)
    }

    fn resolve(&self, reference: Ref) -> Result<TokenIndex, ContractError> {
        match reference {
            Ref::Player(seat) if seat == self.view.seat => Ok(SELF_PLAYER),
            Ref::Player(_) => Ok(OPPONENT_PLAYER),
            Ref::Object(handle) => match &self.links {
                Links::ByIndex(object_index) => object_index
                    .get(&handle)
                    .copied()
                    .ok_or(ContractError::UnknownHandle { handle: handle.0 }),
                Links::ByHandle => Err(ContractError::UnknownHandle { handle: handle.0 }),
            },
        }
    }

    fn ref_code(&self, reference: Option<Ref>) -> Result<i32, ContractError> {
        match (&self.links, reference) {
            (Links::ByHandle, Some(Ref::Object(handle))) => Ok(handle_code(handle)),
            _ => Ok(TokenIndex::code(
                reference
                    .map(|reference| self.resolve(reference))
                    .transpose()?,
            )),
        }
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
            .num(num_slot::DROPPED_TOKENS, self.dropped as f32)
            .num(num_slot::TURN, f32::from(view.turn))
            .num(num_slot::TURNS_REMAINING, f32::from(view.turns_remaining));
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
            .num(num_slot::TRANSFORMED, flag(object.transformed))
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

    /// A group token: its first member's token with the group's count. A
    /// stack run keeps the position of its top member.
    fn group(&self, group: &Group) -> Result<Token, ContractError> {
        let mut token = self.group_member(group.members[0])?;
        let count = u16::try_from(group.members.len()).unwrap_or(u16::MAX);
        token.num[num_slot::COUNT] = f32::from(count) / num_slot::SCALES[num_slot::COUNT];
        Ok(token)
    }

    fn list_entry(entry: &DeckEntry) -> Token {
        let (slot, remaining) = match entry.remaining {
            Remaining::UnseenMain(copies) => (num_slot::UNSEEN_MAIN_COUNT, copies),
            Remaining::AvailableSideboard(copies) => (num_slot::AVAILABLE_SIDEBOARD_COUNT, copies),
        };
        let mut token = Builder::new(TokenType::Deck);
        token
            .cat(cat_slot::CARD_ID, card_code(entry.card))
            .code(cat_slot::OWNER, RelativeSeat::Myself)
            .code(cat_slot::SECTION, entry.remaining.section())
            .num(num_slot::LIST_COUNT, f32::from(entry.list_count))
            .num(slot, f32::from(remaining));
        token.finish()
    }

    fn revealed(card: CardId, copies: u16) -> Token {
        let mut token = Builder::new(TokenType::Deck);
        token
            .cat(cat_slot::CARD_ID, card_code(card))
            .code(cat_slot::OWNER, RelativeSeat::Opponent)
            .num(num_slot::REVEALED_COPIES, f32::from(copies));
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
        for group in &self.groups {
            tokens.push(self.group(group)?);
        }
        tokens.extend(self.view.own_list.entries().iter().map(Self::list_entry));
        tokens.extend(
            self.revealed
                .iter()
                .map(|(card, copies)| Self::revealed(*card, *copies)),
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
            part: values.part,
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

/// The encoding of each of the point's candidates, in the point's order.
/// The environment merges candidates whose encodings are equal before it
/// calls `canonicalize`.
pub fn encode_candidates(
    view: &PublicView,
    point: &DecisionPoint,
) -> Result<Vec<EncodedCandidate>, ContractError> {
    let layout = Layout::new(view, point)?;
    point
        .candidates
        .iter()
        .map(|candidate| layout.candidate(candidate))
        .collect()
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

/// Encodes one decision for the acting seat. The point must be canonical.
/// A view too large for `MAX_TOKENS` loses unreferenced tokens by the
/// overflow policy in `encoder.md`, and the global token's `dropped_tokens`
/// says how many objects they held. A point with more than `MAX_CANDIDATES` candidates fails.
pub fn encode(view: &PublicView, point: &DecisionPoint) -> Result<ObsRow, ContractError> {
    let layout = Layout::new(view, point)?;
    let candidates = point
        .candidates
        .iter()
        .map(|candidate| layout.candidate(candidate))
        .collect::<Result<_, _>>()?;
    ObsRow::new(layout.tokens(point)?, candidates)
}
