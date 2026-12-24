//! A game between a person's seat and the bot's seat with no store, and the
//! stub policies the bot tests inject.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};

use mtg_bots_contract::tensors::ObsRow;
use mtg_engine::action::LoggedAction;
use mtg_engine::deck::loader::{load_deck, load_sideboard, DeckEntry};
use mtg_engine::engine::actions::pregame::set_ready;
use mtg_engine::game::state::{GameState, GameStatus, Player};
use mtg_engine::replay::{has_started, GameLog};
use mtg_engine::soak::Deck;
use mtg_server_sdk::model::{
    BotOpponent as BotOpponentInput, DeckCardCount, DeckCardName, Decklist, DecklistEntry,
    Sideboard,
};

use super::policy::{PolicyError, SeatPolicy};
use super::seat::{BotSeat, Caught, Decision, LogNeed, LogRead, Source};

pub const HUMAN: &str = "human";
pub const BOT: &str = "bot";
pub const GAME_SEED: u64 = 11;
pub const BOT_SEED: u64 = 3;
const HUMAN_SEED: u64 = 4;
/// More decisions than a game between these decks takes.
const MAX_DECISIONS: usize = 20_000;
const STUB_FAILURE: &str = "the stub policy fails";
const STUB_PANIC: &str = "the stub policy panics";

fn client_entries(list: &[DeckEntry]) -> Vec<DecklistEntry> {
    list.iter()
        .map(|entry| DecklistEntry {
            card_name: DeckCardName::try_from(entry.card_name.clone()).expect("a card name"),
            count: DeckCardCount::try_from(i32::try_from(entry.count).expect("a small count"))
                .expect("a card count"),
        })
        .collect()
}

/// The main deck and the sideboard of a preset as a client sends them.
pub fn client_deck(deck: Deck) -> (Vec<DecklistEntry>, Vec<DecklistEntry>) {
    let list = deck.seat_list();
    (client_entries(&list.main), client_entries(&list.sideboard))
}

/// The request member that seats the bot with a preset.
pub fn bot_input(deck: Deck) -> BotOpponentInput {
    let (main, sideboard) = client_deck(deck);
    BotOpponentInput {
        decklist: Decklist::try_from(main).expect("a decklist"),
        sideboard: Some(Sideboard::try_from(sideboard).expect("a sideboard")),
    }
}

/// Chooses a candidate from everything in the row, so two seats that saw
/// different things choose differently.
pub struct RowHashPolicy;

impl SeatPolicy for RowHashPolicy {
    fn choose(&self, row: &ObsRow, _uniform: f64) -> Result<usize, PolicyError> {
        let mut hasher = DefaultHasher::new();
        format!("{row:?}").hash(&mut hasher);
        let candidates = u64::try_from(row.candidates().len()).expect("few candidates");
        Ok(usize::try_from(hasher.finish() % candidates).expect("an index below the count"))
    }
}

/// Fails every decision, as a network that cannot run does.
pub struct FailingPolicy;

impl SeatPolicy for FailingPolicy {
    fn choose(&self, _row: &ObsRow, _uniform: f64) -> Result<usize, PolicyError> {
        Err(PolicyError(STUB_FAILURE.into()))
    }
}

/// Panics on every decision, as a defect in the encoder or the network
/// would.
pub struct PanickingPolicy;

impl SeatPolicy for PanickingPolicy {
    fn choose(&self, _row: &ObsRow, _uniform: f64) -> Result<usize, PolicyError> {
        panic!("{STUB_PANIC}")
    }
}

/// Names a candidate past the end of the row, which is not a legal action.
pub struct UnlistedPolicy;

impl SeatPolicy for UnlistedPolicy {
    fn choose(&self, row: &ObsRow, _uniform: f64) -> Result<usize, PolicyError> {
        Ok(row.candidates().len())
    }
}

/// Counts the rows another policy is asked about.
pub struct Counting<P> {
    pub policy: P,
    pub rows: AtomicUsize,
}

impl<P> Counting<P> {
    pub fn new(policy: P) -> Self {
        Self {
            policy,
            rows: AtomicUsize::new(0),
        }
    }

    pub fn rows(&self) -> usize {
        self.rows.load(Ordering::Relaxed)
    }
}

impl<P: SeatPolicy> SeatPolicy for Counting<P> {
    fn choose(&self, row: &ObsRow, uniform: f64) -> Result<usize, PolicyError> {
        self.rows.fetch_add(1, Ordering::Relaxed);
        self.policy.choose(row, uniform)
    }
}

/// How many decisions of the bot each source chose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub pregame: usize,
    pub forced: usize,
    pub policy: usize,
    pub fallback: usize,
    pub last_resort: usize,
    /// Actions the engine refused, from either seat.
    pub refused: usize,
}

impl Tally {
    fn count(&mut self, source: Source) {
        let count = match source {
            Source::Pregame => &mut self.pregame,
            Source::Forced => &mut self.forced,
            Source::Policy => &mut self.policy,
            Source::Fallback => &mut self.fallback,
            Source::LastResort => &mut self.last_resort,
        };
        *count += 1;
    }
}

/// A started game with the person in the first seat and the bot in the
/// second, and the log a store would keep for it.
pub struct Table {
    pub state: GameState,
    pub log: Option<GameLog>,
    pub bot: BotSeat,
    /// The purposeful bot plays the person's seat: this seat never follows
    /// the game, so no policy is asked.
    human: BotSeat,
    pub tally: Tally,
}

impl Table {
    pub fn new(human_deck: Deck, bot_deck: Deck) -> Self {
        let mut state = GameState::new(
            "game",
            "Against the bot",
            vec![Player::new(HUMAN, "Person"), Player::bot(BOT, "Bot")],
            GAME_SEED,
        );
        for (player, deck) in [(HUMAN, human_deck), (BOT, bot_deck)] {
            let list = deck.seat_list();
            load_deck(&mut state, player, &list.main).expect("a preset main deck loads");
            load_sideboard(&mut state, player, &list.sideboard).expect("a preset sideboard loads");
        }
        for player in [HUMAN, BOT] {
            set_ready(&mut state, player, true).expect("a seated player readies");
        }
        Self {
            state,
            log: None,
            bot: BotSeat::new(BOT, BOT_SEED),
            human: BotSeat::new(HUMAN, HUMAN_SEED),
            tally: Tally::default(),
        }
    }

    /// Applies the actions as a store saves them: the state a game starts
    /// with opens the log, and every later action is appended. Stops at the
    /// first action the engine refuses.
    fn apply(&mut self, player: &str, decision: &Decision) -> bool {
        for action in &decision.actions {
            let logged = LoggedAction::new(player, action.clone());
            if logged.apply(&mut self.state).is_err() {
                self.tally.refused += 1;
                return false;
            }
            match &mut self.log {
                Some(log) => log.actions.push(logged),
                None if has_started(self.state.status) => {
                    self.log = Some(GameLog {
                        starting_state: self.state.clone(),
                        actions: vec![],
                    });
                }
                None => {}
            }
        }
        true
    }

    /// Replaces the bot's seat with a new one, as a restart of the server
    /// does. The new seat reads the log before it decides.
    pub fn restart_bot(&mut self) {
        self.bot = BotSeat::new(BOT, BOT_SEED);
    }

    /// Has the bot's seat follow the logged actions it has not followed, as
    /// the server does before each decision of the bot.
    pub fn follow_bot(&mut self) {
        let read = match self.bot.log_need(&self.state) {
            LogNeed::Nothing => LogRead::Nothing,
            LogNeed::FromStart => LogRead::FromStart(self.log.clone().map(Box::new)),
            LogNeed::After(followed) => LogRead::After(
                self.log
                    .iter()
                    .flat_map(|log| log.actions.iter().skip(followed))
                    .cloned()
                    .collect(),
            ),
        };
        assert_eq!(self.bot.follow(read, &self.state), Caught::Up);
    }

    /// One decision of the bot, if the game waits on it.
    pub fn bot_decides(&mut self, policy: Option<&dyn SeatPolicy>) -> Option<Source> {
        self.follow_bot();
        let decision = self.bot.decide(&self.state, policy)?;
        if self.apply(BOT, &decision) {
            self.bot.accepted();
        } else {
            self.bot.refused();
        }
        self.tally.count(decision.source);
        Some(decision.source)
    }

    fn human_decides(&mut self) -> bool {
        let Some(decision) = self.human.decide(&self.state, None) else {
            return false;
        };
        if self.apply(HUMAN, &decision) {
            self.human.accepted();
        } else {
            self.human.refused();
        }
        true
    }

    /// Plays both seats until the game ends or `more` says to stop. Returns
    /// whether the game ended.
    pub fn play_while(
        &mut self,
        policy: Option<&dyn SeatPolicy>,
        mut more: impl FnMut(&Self) -> bool,
    ) -> bool {
        for _ in 0..MAX_DECISIONS {
            if self.state.status == GameStatus::Finished {
                return true;
            }
            if !more(self) {
                return false;
            }
            let bot_acted = self.bot_decides(policy).is_some();
            let human_acted = self.human_decides();
            assert!(
                bot_acted || human_acted || self.state.status == GameStatus::Finished,
                "the game waits on nobody at turn {}",
                self.state.turn_number
            );
        }
        false
    }

    pub fn play(&mut self, policy: Option<&dyn SeatPolicy>) -> bool {
        self.play_while(policy, |_| true)
    }

    /// How many actions the log holds.
    pub fn logged_count(&self) -> usize {
        self.log.as_ref().map_or(0, |log| log.actions.len())
    }

    /// The engine actions of the game since it started, as JSON.
    pub fn logged_actions(&self) -> Vec<serde_json::Value> {
        self.log
            .iter()
            .flat_map(|log| &log.actions)
            .map(|action| serde_json::to_value(action).expect("a logged action serializes"))
            .collect()
    }
}
