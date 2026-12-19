//! A synthetic game state with its hidden parts: both libraries in order and
//! both hands. It is shaped like a Ruby Storm or Esper Goryo's game, with
//! storm turns, reanimation turns, combat, searches and a busy stack, but it
//! follows no rules engine.

use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::view::{Counters, ManaPool};
use mtg_bots_contract::vocab::{DecisionKind, Phase, Seat, StackKind, Vocabulary, Zone};
use mtg_bots_contract::TURN_CAP;
use std::iter::once;
use std::mem;

use rand::seq::SliceRandom;
use rand::Rng;

use crate::synthetic::cards::{CardBook, CardKind, SyntheticDeck};

/// The environment's key for an object. It is fixed when the object is
/// created, so it never depends on library order or hand contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EngineId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableRef {
    Object(EngineId),
    Player(Seat),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableCombat {
    Attacking(TableRef),
    Blocking(EngineId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableZone {
    /// The position is the index in `Table::libraries`.
    Library,
    Hand,
    Battlefield {
        tapped: bool,
        summoning_sick: bool,
        damage: u32,
        attached_to: Option<EngineId>,
        combat: Option<TableCombat>,
    },
    /// The position is the index in `Table::stack`.
    Stack {
        kind: StackKind,
        target: Option<TableRef>,
    },
    Graveyard,
    Exile {
        face_down: bool,
    },
}

impl TableZone {
    pub fn zone(&self) -> Zone {
        match self {
            Self::Library => Zone::Library,
            Self::Hand => Zone::Hand,
            Self::Battlefield { .. } => Zone::Battlefield,
            Self::Stack { .. } => Zone::Stack,
            Self::Graveyard => Zone::Graveyard,
            Self::Exile { .. } => Zone::Exile,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableObject {
    pub engine: EngineId,
    pub card: CardId,
    pub owner: Seat,
    pub controller: Seat,
    pub is_token: bool,
    pub counters: Counters,
    pub linked: bool,
    /// The turn the object last became public, which orders its handle.
    pub seen_at: u16,
    pub zone: TableZone,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TablePlayer {
    pub life: i32,
    pub pool: ManaPool,
    pub spells_cast_this_turn: u16,
    pub lands_played_this_turn: u16,
    pub energy: u16,
    pub mulligans: u16,
}

/// The decks of the two seats. The first deck is on the play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SeatCell {
    pub play: SyntheticDeck,
    pub draw: SyntheticDeck,
}

impl SeatCell {
    pub const ALL: [Self; 4] = [
        Self {
            play: SyntheticDeck::RubyStorm,
            draw: SyntheticDeck::EsperGoryos,
        },
        Self {
            play: SyntheticDeck::EsperGoryos,
            draw: SyntheticDeck::RubyStorm,
        },
        Self {
            play: SyntheticDeck::RubyStorm,
            draw: SyntheticDeck::RubyStorm,
        },
        Self {
            play: SyntheticDeck::EsperGoryos,
            draw: SyntheticDeck::EsperGoryos,
        },
    ];

    pub fn deck(self, seat: Seat) -> SyntheticDeck {
        match seat {
            Seat::Play => self.play,
            Seat::Draw => self.draw,
        }
    }
}

/// The ranges the generator draws from. The storm limit (40 spells) and
/// the Griselbrand limit (three activations) are set high on purpose, so
/// the token budget test covers turns longer than most games reach. The
/// environment's fuzz corpus will replace this estimate with measured
/// states.
pub(crate) struct Limits {
    pub starting_life: i32,
    pub hand_size: usize,
    pub common_turns: u16,
    pub long_turns: u16,
    pub longest_turns: u16,
    pub long_share: f64,
    pub longest_share: f64,
    pub mulligan_shares: [f64; 2],
    pub max_storm: u16,
    pub storm_turn_share: f64,
    pub reanimation_share: f64,
    pub griselbrand_draw: usize,
    pub max_griselbrand_activations: usize,
    pub griselbrand_life: i32,
    pub search_share: f64,
    pub scry_share: f64,
    pub max_scry: usize,
    pub stack_share: f64,
    pub max_stack: usize,
    pub impulse_exile: usize,
    pub impulse_share: f64,
    pub cast_share: f64,
    pub tapped_share: f64,
    pub fetch_used_share: f64,
    pub max_pool: u16,
    pub max_energy: u16,
    pub creature_dies_share: f64,
    pub counter_share: f64,
    pub other_prior: f32,
    pub response_share: f64,
    pub warrens_share: f64,
    pub grapeshot_share: f64,
    pub attack_share: f64,
    pub block_share: f64,
    pub controller_share: f64,
}

pub(crate) const LIMITS: Limits = Limits {
    starting_life: 20,
    hand_size: 7,
    common_turns: 10,
    long_turns: 30,
    longest_turns: 50,
    long_share: 0.1,
    longest_share: 0.02,
    mulligan_shares: [0.22, 0.08],
    max_storm: 40,
    storm_turn_share: 0.3,
    reanimation_share: 0.3,
    griselbrand_draw: 7,
    max_griselbrand_activations: 3,
    griselbrand_life: 7,
    search_share: 0.1,
    scry_share: 0.2,
    max_scry: 3,
    stack_share: 0.3,
    max_stack: 4,
    impulse_exile: 2,
    impulse_share: 0.4,
    cast_share: 0.5,
    tapped_share: 0.5,
    fetch_used_share: 0.5,
    max_pool: 5,
    max_energy: 6,
    creature_dies_share: 0.3,
    counter_share: 0.1,
    other_prior: 0.05,
    response_share: 0.2,
    warrens_share: 0.5,
    grapeshot_share: 0.5,
    attack_share: 0.6,
    block_share: 0.5,
    controller_share: 0.5,
};

const SEATS: [Seat; 2] = [Seat::Play, Seat::Draw];

const STACK_KINDS: [StackKind; 3] = [
    StackKind::Spell,
    StackKind::ActivatedAbility,
    StackKind::TriggeredAbility,
];

const COMBAT_KINDS: [DecisionKind; 3] = [
    DecisionKind::Attacker,
    DecisionKind::AttackTarget,
    DecisionKind::Blocker,
];

/// The phase each decision kind happens in, when it has one.
const KIND_PHASES: [(DecisionKind, Phase); 4] = [
    (DecisionKind::Mulligan, Phase::Pregame),
    (DecisionKind::Attacker, Phase::DeclareAttackers),
    (DecisionKind::AttackTarget, Phase::DeclareAttackers),
    (DecisionKind::Blocker, Phase::DeclareBlockers),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub cell: SeatCell,
    pub turn: u16,
    pub phase: Phase,
    pub active: Seat,
    pub priority: Seat,
    pub players: [TablePlayer; 2],
    pub objects: Vec<TableObject>,
    /// Each seat's library, top first.
    pub libraries: [Vec<EngineId>; 2],
    /// The stack, top first.
    pub stack: Vec<EngineId>,
    /// How many cards from the top of its library each seat knows.
    pub known_top: [usize; 2],
    /// The seat that is searching its library and so sees all of it.
    pub searching: Option<Seat>,
    next_engine: u32,
}

fn turns_taken(turn: u16, seat: Seat) -> u16 {
    match seat {
        Seat::Play => turn.div_ceil(2),
        Seat::Draw => turn / 2,
    }
}

impl Table {
    fn object(&self, engine: EngineId) -> &TableObject {
        self.objects
            .iter()
            .find(|object| object.engine == engine)
            .expect("the engine id names a table object")
    }

    fn object_mut(&mut self, engine: EngineId) -> &mut TableObject {
        self.objects
            .iter_mut()
            .find(|object| object.engine == engine)
            .expect("the engine id names a table object")
    }

    fn create(&mut self, card: CardId, owner: Seat, is_token: bool, zone: TableZone) -> EngineId {
        let engine = EngineId(self.next_engine);
        self.next_engine += 1;
        self.objects.push(TableObject {
            engine,
            card,
            owner,
            controller: owner,
            is_token,
            counters: Counters::default(),
            linked: false,
            seen_at: self.turn,
            zone,
        });
        engine
    }

    fn in_zone(&self, seat: Seat, matches: impl Fn(&TableZone) -> bool) -> Vec<EngineId> {
        self.objects
            .iter()
            .filter(|object| object.owner == seat && matches(&object.zone))
            .map(|object| object.engine)
            .collect()
    }

    fn hand(&self, seat: Seat) -> Vec<EngineId> {
        self.in_zone(seat, |zone| *zone == TableZone::Hand)
    }

    fn draw(&mut self, seat: Seat, count: usize) -> Vec<EngineId> {
        let take = count.min(self.libraries[seat.index()].len());
        let drawn: Vec<EngineId> = self.libraries[seat.index()].drain(..take).collect();
        for engine in &drawn {
            self.object_mut(*engine).zone = TableZone::Hand;
        }
        drawn
    }

    fn mill(&mut self, seat: Seat, count: usize, zone: TableZone, linked: bool) {
        let take = count.min(self.libraries[seat.index()].len());
        let cards: Vec<EngineId> = self.libraries[seat.index()].drain(..take).collect();
        let turn = self.turn;
        for engine in cards {
            let object = self.object_mut(engine);
            object.zone = zone.clone();
            object.linked = linked;
            object.seen_at = turn;
        }
    }

    fn put(&mut self, engine: EngineId, zone: TableZone, seen_at: u16) {
        let object = self.object_mut(engine);
        object.zone = zone;
        object.seen_at = seen_at;
    }

    fn push_stack(&mut self, engine: EngineId) {
        self.stack.insert(0, engine);
    }

    /// A new game state for `cell` in which the priority seat faces a
    /// decision of `kind`.
    pub fn deal(book: &CardBook, cell: SeatCell, kind: DecisionKind, rng: &mut impl Rng) -> Self {
        let pregame = kind == DecisionKind::Mulligan;
        let turn = if pregame { 1 } else { sample_turn(rng) };
        let active = if turn % 2 == 1 {
            Seat::Play
        } else {
            Seat::Draw
        };
        let phase = KIND_PHASES
            .iter()
            .find(|(phase_kind, _)| *phase_kind == kind)
            .map(|(_, phase)| *phase)
            .unwrap_or_else(|| sample_phase(rng));
        let priority = match kind {
            DecisionKind::Blocker => active.opponent(),
            _ if rng.gen_bool(LIMITS.response_share) => active.opponent(),
            _ => active,
        };
        let mut table = Self {
            cell,
            turn,
            phase,
            active,
            priority,
            players: [TablePlayer::default(), TablePlayer::default()],
            objects: Vec::new(),
            libraries: [Vec::new(), Vec::new()],
            stack: Vec::new(),
            known_top: [0, 0],
            searching: None,
            next_engine: 0,
        };
        for seat in SEATS {
            table.open(book, seat, rng);
        }
        if pregame {
            return table;
        }
        for seat in SEATS {
            table.play_out(book, seat, rng);
        }
        table.overlay(book, kind, rng);
        table
    }

    fn open(&mut self, book: &CardBook, seat: Seat, rng: &mut impl Rng) {
        let deck = book.deck(self.cell.deck(seat));
        let mut library = Vec::with_capacity(deck.main.len());
        for card in &deck.main {
            library.push(self.create(*card, seat, false, TableZone::Library));
        }
        library.shuffle(rng);
        self.libraries[seat.index()] = library;
        let draw = rng.gen::<f64>();
        let [one, two] = LIMITS.mulligan_shares;
        let mulligans = if draw < two {
            2
        } else if draw < two + one {
            1
        } else {
            0
        };
        let player = &mut self.players[seat.index()];
        player.life = LIMITS.starting_life;
        player.mulligans = u16::try_from(mulligans).expect("small");
        self.draw(seat, LIMITS.hand_size);
        let hand = self.hand(seat);
        for engine in hand.iter().take(mulligans) {
            self.object_mut(*engine).zone = TableZone::Library;
            self.libraries[seat.index()].push(*engine);
        }
    }

    fn play_out(&mut self, book: &CardBook, seat: Seat, rng: &mut impl Rng) {
        let taken = turns_taken(self.turn, seat);
        let skipped_draw = u16::from(seat == Seat::Play);
        self.draw(seat, usize::from(taken.saturating_sub(skipped_draw)));
        let hand = self.hand(seat);
        let (lands, spells): (Vec<EngineId>, Vec<EngineId>) = hand
            .into_iter()
            .partition(|engine| book.traits(self.object(*engine).card).kind == CardKind::Land);
        for land in lands.into_iter().take(usize::from(taken)) {
            let seen_at = rng.gen_range(1..=self.turn);
            let fetch = book.traits(self.object(land).card).abilities > 0;
            if fetch && rng.gen_bool(LIMITS.fetch_used_share) {
                self.put(land, TableZone::Graveyard, seen_at);
                self.fetch_basic(book, seat, seen_at, rng);
            } else {
                let tapped = rng.gen_bool(LIMITS.tapped_share);
                self.put(land, battlefield(tapped, false), seen_at);
            }
        }
        for spell in spells {
            if !rng.gen_bool(LIMITS.cast_share) {
                continue;
            }
            let seen_at = rng.gen_range(1..=self.turn);
            let traits = book.traits(self.object(spell).card);
            match traits.kind {
                CardKind::Spell | CardKind::Land => {
                    self.put(spell, TableZone::Graveyard, seen_at);
                }
                CardKind::Creature { power, toughness } => {
                    if rng.gen_bool(LIMITS.creature_dies_share) {
                        self.put(spell, TableZone::Graveyard, seen_at);
                        continue;
                    }
                    let damage = rng.gen_range(0..u32::try_from(toughness).unwrap_or(1).max(1));
                    let sick = seen_at == self.turn && seat == self.active;
                    let mut zone = battlefield(false, sick);
                    if let TableZone::Battlefield { damage: slot, .. } = &mut zone {
                        *slot = damage;
                    }
                    self.put(spell, zone, seen_at);
                    if rng.gen_bool(LIMITS.counter_share) {
                        self.object_mut(spell).counters.plus_one =
                            u16::try_from(power.max(1)).unwrap_or(1);
                    }
                }
                CardKind::Planeswalker { loyalty } => {
                    self.put(spell, battlefield(false, false), seen_at);
                    self.object_mut(spell).counters.loyalty = loyalty;
                }
                CardKind::Permanent => {
                    self.put(spell, battlefield(false, false), seen_at);
                }
            }
        }
        let hand = self.hand(seat);
        if seat != self.active && hand.len() > LIMITS.hand_size {
            for engine in &hand[LIMITS.hand_size..] {
                let turn = self.turn;
                self.put(*engine, TableZone::Graveyard, turn);
            }
        }
        let player = &mut self.players[seat.index()];
        player.energy = rng.gen_range(0..=LIMITS.max_energy);
        player.life = rng.gen_range(1..=LIMITS.starting_life);
        if seat == self.active {
            player.lands_played_this_turn = rng.gen_range(0..=1);
            player.pool = sample_pool(rng);
        }
    }

    fn fetch_basic(&mut self, book: &CardBook, seat: Seat, seen_at: u16, rng: &mut impl Rng) {
        let library = &self.libraries[seat.index()];
        let candidates: Vec<usize> = (0..library.len())
            .filter(|position| {
                let traits = book.traits(self.object(library[*position]).card);
                traits.kind == CardKind::Land && traits.abilities == 0
            })
            .collect();
        if let Some(position) = candidates.choose(rng) {
            let engine = self.libraries[seat.index()].remove(*position);
            let tapped = rng.gen_bool(LIMITS.tapped_share);
            self.put(engine, battlefield(tapped, false), seen_at);
            self.libraries[seat.index()].shuffle(rng);
        }
    }

    fn overlay(&mut self, book: &CardBook, kind: DecisionKind, rng: &mut impl Rng) {
        let active = self.active;
        let active_deck = self.cell.deck(active);
        if active_deck == SyntheticDeck::RubyStorm && rng.gen_bool(LIMITS.storm_turn_share) {
            self.storm_turn(book, active, rng);
        }
        if active_deck == SyntheticDeck::EsperGoryos && rng.gen_bool(LIMITS.reanimation_share) {
            self.reanimation_turn(book, active, rng);
        }
        for seat in SEATS {
            if self.cast_this_turn(book, seat) && rng.gen_bool(LIMITS.impulse_share) {
                self.mill(
                    seat,
                    LIMITS.impulse_exile,
                    TableZone::Exile { face_down: false },
                    true,
                );
            }
        }
        if rng.gen_bool(LIMITS.stack_share) {
            self.busy_stack(book, rng);
        }
        if COMBAT_KINDS.contains(&kind) {
            self.combat(book, rng);
        }
        if rng.gen_bool(LIMITS.search_share) {
            self.searching = Some(self.priority);
        } else if rng.gen_bool(LIMITS.scry_share) {
            let seat = self.priority;
            let known = rng.gen_range(1..=LIMITS.max_scry);
            self.known_top[seat.index()] = known.min(self.libraries[seat.index()].len());
        }
    }

    fn cast_this_turn(&self, book: &CardBook, seat: Seat) -> bool {
        self.objects.iter().any(|object| {
            object.owner == seat
                && object.zone == TableZone::Graveyard
                && book.traits(object.card).kind == CardKind::Spell
                && object.seen_at == self.turn
        })
    }

    /// A Ruby Storm turn: up to `max_storm` spells cast, with Empty the
    /// Warrens resolved and Grapeshot copies on the stack.
    fn storm_turn(&mut self, book: &CardBook, seat: Seat, rng: &mut impl Rng) {
        let storm = rng.gen_range(0..=LIMITS.max_storm);
        let turn = self.turn;
        self.players[seat.index()].spells_cast_this_turn = storm;
        self.players[seat.index()].pool = sample_pool(rng);
        let spells: Vec<EngineId> = self
            .objects
            .iter()
            .filter(|object| {
                object.owner == seat
                    && matches!(object.zone, TableZone::Library | TableZone::Hand)
                    && book.traits(object.card).kind == CardKind::Spell
            })
            .map(|object| object.engine)
            .collect();
        for engine in spells.into_iter().take(usize::from(storm)) {
            self.libraries[seat.index()].retain(|card| *card != engine);
            self.put(engine, TableZone::Graveyard, turn);
        }
        if rng.gen_bool(LIMITS.warrens_share) {
            let copies = rng.gen_range(0..=storm);
            let warrens = self.create(book.empty_the_warrens, seat, false, TableZone::Graveyard);
            self.object_mut(warrens).seen_at = turn;
            for _ in 0..2 * (u32::from(copies) + 1) {
                self.create(book.goblin_token, seat, true, battlefield(false, true));
            }
        }
        if rng.gen_bool(LIMITS.grapeshot_share) {
            let opponent = seat.opponent();
            let targets: Vec<TableRef> = once(TableRef::Player(opponent))
                .chain(self.permanents(opponent).into_iter().map(TableRef::Object))
                .collect();
            for _ in 0..=storm {
                let target = targets.choose(rng).copied();
                let copy = self.create(
                    book.grapeshot,
                    seat,
                    false,
                    TableZone::Stack {
                        kind: StackKind::Spell,
                        target,
                    },
                );
                self.push_stack(copy);
            }
        }
    }

    /// An Esper Goryo's turn: a reanimated Griselbrand that has drawn up to
    /// `max_griselbrand_activations` times seven cards.
    fn reanimation_turn(&mut self, book: &CardBook, seat: Seat, rng: &mut impl Rng) {
        let turn = self.turn;
        let griselbrand = self
            .objects
            .iter()
            .find(|object| object.owner == seat && object.card == book.griselbrand)
            .map(|object| object.engine)
            .expect("Esper Goryo's runs Griselbrand");
        self.libraries[seat.index()].retain(|card| *card != griselbrand);
        self.put(griselbrand, battlefield(false, true), turn);
        let activations = rng.gen_range(0..=LIMITS.max_griselbrand_activations);
        for _ in 0..activations {
            self.draw(seat, LIMITS.griselbrand_draw);
            let player = &mut self.players[seat.index()];
            player.life = (player.life - LIMITS.griselbrand_life).max(1);
        }
    }

    fn permanents(&self, seat: Seat) -> Vec<EngineId> {
        self.objects
            .iter()
            .filter(|object| {
                object.controller == seat && matches!(object.zone, TableZone::Battlefield { .. })
            })
            .map(|object| object.engine)
            .collect()
    }

    fn creatures(&self, book: &CardBook, seat: Seat) -> Vec<EngineId> {
        self.permanents(seat)
            .into_iter()
            .filter(|engine| {
                matches!(
                    book.traits(self.object(*engine).card).kind,
                    CardKind::Creature { .. }
                )
            })
            .collect()
    }

    fn busy_stack(&mut self, book: &CardBook, rng: &mut impl Rng) {
        let depth = rng.gen_range(1..=LIMITS.max_stack);
        for _ in 0..depth {
            let seat = if rng.gen_bool(LIMITS.controller_share) {
                Seat::Play
            } else {
                Seat::Draw
            };
            let hand = self.hand(seat);
            let Some(engine) = hand.choose(rng).copied() else {
                continue;
            };
            if book.traits(self.object(engine).card).kind == CardKind::Land {
                continue;
            }
            let opponent = seat.opponent();
            let targets: Vec<TableRef> = once(TableRef::Player(opponent))
                .chain(self.permanents(opponent).into_iter().map(TableRef::Object))
                .chain(self.stack.iter().copied().map(TableRef::Object))
                .collect();
            let kind = *STACK_KINDS.choose(rng).expect("non-empty");
            let target = targets.choose(rng).copied();
            let turn = self.turn;
            self.put(engine, TableZone::Stack { kind, target }, turn);
            self.push_stack(engine);
        }
    }

    fn combat(&mut self, book: &CardBook, rng: &mut impl Rng) {
        let attacker_seat = self.active;
        let defender = attacker_seat.opponent();
        let defender_targets: Vec<TableRef> = once(TableRef::Player(defender))
            .chain(
                self.permanents(defender)
                    .into_iter()
                    .filter(|engine| {
                        matches!(
                            book.traits(self.object(*engine).card).kind,
                            CardKind::Planeswalker { .. }
                        )
                    })
                    .map(TableRef::Object),
            )
            .collect();
        let attackers: Vec<EngineId> = self
            .creatures(book, attacker_seat)
            .into_iter()
            .filter(|_| rng.gen_bool(LIMITS.attack_share))
            .collect();
        for attacker in &attackers {
            let target = *defender_targets
                .choose(rng)
                .expect("the player is a target");
            if let TableZone::Battlefield { combat, tapped, .. } =
                &mut self.object_mut(*attacker).zone
            {
                *combat = Some(TableCombat::Attacking(target));
                *tapped = true;
            }
        }
        if self.phase != Phase::DeclareBlockers || attackers.is_empty() {
            return;
        }
        for blocker in self.creatures(book, defender) {
            if !rng.gen_bool(LIMITS.block_share) {
                continue;
            }
            let attacker = *attackers.choose(rng).expect("non-empty");
            if let TableZone::Battlefield { combat, .. } = &mut self.object_mut(blocker).zone {
                *combat = Some(TableCombat::Blocking(attacker));
            }
        }
    }

    pub fn turns_remaining(&self) -> u16 {
        TURN_CAP.saturating_sub(self.turn)
    }

    /// Reorders everything the observing seat cannot see: both libraries
    /// below the cards a seat knows, and the opponent's hand against the
    /// opponent's library. It also reorders the object storage, which no
    /// observation may depend on.
    pub fn permute_hidden(&mut self, observer: Seat, rng: &mut impl Rng) {
        for seat in SEATS {
            let known = self.known_top[seat.index()];
            self.libraries[seat.index()][known..].shuffle(rng);
        }
        let opponent = observer.opponent();
        let hand = self.hand(opponent);
        let known = self.known_top[opponent.index()];
        for engine in hand {
            let library = &self.libraries[opponent.index()];
            if library.len() <= known || !rng.gen_bool(0.5) {
                continue;
            }
            let position = rng.gen_range(known..library.len());
            let swapped = mem::replace(&mut self.libraries[opponent.index()][position], engine);
            self.object_mut(engine).zone = TableZone::Library;
            self.object_mut(swapped).zone = TableZone::Hand;
        }
        self.objects.shuffle(rng);
    }
}

fn battlefield(tapped: bool, summoning_sick: bool) -> TableZone {
    TableZone::Battlefield {
        tapped,
        summoning_sick,
        damage: 0,
        attached_to: None,
        combat: None,
    }
}

fn sample_turn(rng: &mut impl Rng) -> u16 {
    let draw = rng.gen::<f64>();
    let most = if draw < LIMITS.longest_share {
        LIMITS.longest_turns
    } else if draw < LIMITS.longest_share + LIMITS.long_share {
        LIMITS.long_turns
    } else {
        LIMITS.common_turns
    };
    rng.gen_range(1..=most)
}

fn sample_phase(rng: &mut impl Rng) -> Phase {
    let playable: Vec<Phase> = Phase::ALL
        .iter()
        .copied()
        .filter(|phase| *phase != Phase::Pregame)
        .collect();
    *playable.choose(rng).expect("non-empty")
}

fn sample_pool(rng: &mut impl Rng) -> ManaPool {
    let mut amount = || rng.gen_range(0..=LIMITS.max_pool);
    ManaPool {
        white: amount(),
        blue: amount(),
        black: amount(),
        red: amount(),
        green: amount(),
        colorless: amount(),
    }
}
