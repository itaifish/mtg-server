//! State surgery for the list leak test: every object of the opponent that a
//! seat cannot name becomes another card, in the game, in the state recorded
//! at the start and in the opponent's starting copies.

use std::collections::HashMap;
use std::sync::Arc;

use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::vocab::Seat;
use mtg_engine::cards::{all_card_names, card_by_name};
use mtg_engine::game::card::{CardDefinition, CardInstance, ObjectId};
use mtg_engine::game::effect::allosaurus::face_down_definition;
use mtg_engine::game::state::is_face_down;
use mtg_engine::game::zone::ZoneType;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::{setup_fault, Env};
use crate::fault::EnvFault;
use crate::lists::SeatCopies;

/// How many objects of each hidden kind a rewrite changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rewritten {
    pub hand: usize,
    pub library: usize,
    pub sideboard: usize,
    pub face_down: usize,
}

/// Where a hidden object of the opponent is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hidden {
    Hand,
    Library,
    Sideboard,
    FaceDown,
}

impl Rewritten {
    pub fn total(&self) -> usize {
        self.hand + self.library + self.sideboard + self.face_down
    }

    fn count(&mut self, kind: Hidden) {
        let count = match kind {
            Hidden::Hand => &mut self.hand,
            Hidden::Library => &mut self.library,
            Hidden::Sideboard => &mut self.sideboard,
            Hidden::FaceDown => &mut self.face_down,
        };
        *count += 1;
    }
}

/// Where `put_face_down` puts a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceDownZone {
    /// CR 701.40: a manifested card.
    Battlefield,
    /// CR 702.75: a card exiled face down by hideaway.
    Exile,
}

impl FaceDownZone {
    fn zone(self) -> ZoneType {
        match self {
            Self::Battlefield => ZoneType::Battlefield,
            Self::Exile => ZoneType::Exile,
        }
    }
}

/// Every registry card with a card table row, by name in name order, so a
/// seed picks the same card on every run and the rewritten starting copies
/// still form a list.
fn registry() -> Vec<&'static CardDefinition> {
    let tables = Tables::embedded();
    let mut names = all_card_names();
    names.sort_unstable();
    names
        .into_iter()
        .filter(|name| tables.cards.id(name).is_some())
        .filter_map(card_by_name)
        .collect()
}

/// `copies` with each copy whose key `picked` names printed as the picked
/// card.
fn rewrite_copies(
    copies: &SeatCopies,
    picked: &HashMap<ObjectId, CardDefinition>,
) -> Result<SeatCopies, EnvFault> {
    let tables = Tables::embedded();
    SeatCopies::new(copies.copies().map(|(key, section, card)| {
        let printed = picked.get(key).map_or(card, |definition| {
            tables.cards.id(&definition.name).unwrap_or(CardId::UNKNOWN)
        });
        (*key, section, printed)
    }))
    .map_err(|error| setup_fault(error.to_string()))
}

impl Env {
    /// Rewrites every object of `seat`'s opponent that `seat` cannot name to
    /// a card drawn from the registry with `seed`: the cards of its hand,
    /// library and sideboard, and the real card under each face-down
    /// permanent or exiled card it controls. An object `seat` holds a handle
    /// for stays, as the seat sees it. Then the current decision is listed
    /// again from the changed game, as `perturb_hidden` does.
    pub fn rewrite_hidden(&mut self, seat: Seat, seed: u64) -> Result<Rewritten, EnvFault> {
        let cards = registry();
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut pick = || -> CardDefinition {
            (*cards.choose(&mut rng).expect("the registry has cards")).clone()
        };
        let opponent = self.seats.id(seat.opponent()).to_owned();
        let handles = &self.handles[seat.index()];
        let mut hidden: Vec<(ObjectId, Hidden)> = vec![];
        if let Some(zones) = self.state.player_zones.get(&opponent) {
            let zones: [(Vec<ObjectId>, Hidden); 3] = [
                (zones.hand.iter().copied().collect(), Hidden::Hand),
                (zones.library.clone(), Hidden::Library),
                (zones.sideboard.iter().copied().collect(), Hidden::Sideboard),
            ];
            for (objects, kind) in zones {
                hidden.extend(
                    objects
                        .into_iter()
                        .filter(|object| handles.handle(*object).is_none())
                        .map(|object| (object, kind)),
                );
            }
        }
        let mut rewritten = Rewritten::default();
        let mut picked: HashMap<ObjectId, CardDefinition> = HashMap::new();
        for (object, kind) in hidden {
            let Some(card) = self.state.objects.get_mut(&object) else {
                continue;
            };
            let definition = pick();
            picked.insert(card.copy_key(), definition.clone());
            *card = CardInstance::new(object, card.owner.clone(), definition);
            rewritten.count(kind);
        }
        let face_down: Vec<ObjectId> = self
            .state
            .battlefield
            .iter()
            .chain(&self.state.exile)
            .copied()
            .filter(|object| {
                self.state.objects.get(object).is_some_and(|card| {
                    is_face_down(card) && card.controller() == opponent.as_str()
                })
            })
            .collect();
        for object in face_down {
            if let Some(card) = self.state.objects.get_mut(&object) {
                let definition = pick();
                picked.insert(card.copy_key(), definition.clone());
                card.copied_card = Some(Box::new(definition));
                rewritten.count(Hidden::FaceDown);
            }
        }
        for card in Arc::make_mut(&mut self.start).objects.values_mut() {
            if let Some(definition) = picked.get(&card.copy_key()) {
                *card = CardInstance::new(card.id, card.owner.clone(), definition.clone());
            }
        }
        let opponent_seat = seat.opponent().index();
        self.copies[opponent_seat] = rewrite_copies(&self.copies[opponent_seat], &picked)?;
        self.relist(seat)?;
        Ok(rewritten)
    }

    /// Turns the top card of `owner`'s library face down in `zone`, as
    /// manifest dread and hideaway do, so the list leak test covers a
    /// face-down card in every game. Returns the card, or `None` when the
    /// library is empty.
    pub fn put_face_down(
        &mut self,
        owner: Seat,
        zone: FaceDownZone,
    ) -> Result<Option<ObjectId>, EnvFault> {
        let player = self.seats.id(owner).to_owned();
        let Some(object) = self
            .state
            .player_zones
            .get(&player)
            .and_then(|zones| zones.library.first().copied())
        else {
            return Ok(None);
        };
        self.state.move_object(object, zone.zone());
        if let Some(card) = self.state.objects.get_mut(&object) {
            let hidden = face_down_definition(&card.definition);
            card.become_copy(hidden);
        }
        if let Some(seat) = self.to_act() {
            self.relist(seat)?;
        }
        Ok(Some(object))
    }

    /// Lists the current decision again from the changed game, as
    /// `perturb_hidden` does.
    fn relist(&mut self, seat: Seat) -> Result<(), EnvFault> {
        self.memo.borrow_mut().clear();
        self.sync();
        if self.to_act() == Some(seat) {
            if let Some(shown) = self.shown.take() {
                self.building = Some((shown.seat, shown.build));
            }
            self.refresh()?;
        }
        Ok(())
    }
}
