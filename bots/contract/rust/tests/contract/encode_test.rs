use mtg_bots_contract::constants::{cand_num_slot, cat_slot, num_slot, NO_REF};
use mtg_bots_contract::encode::{canonicalize, encode};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::handles::{HandleAllocator, Sighting};
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::lists::{DeckList, RevealedCards};
use mtg_bots_contract::tensors::{ObsRow, TokenIndex};
use mtg_bots_contract::view::{
    Candidate, CandidateValues, Combat, Counters, Creature, DecisionPoint, Handle, ManaPool,
    ObjectView, Place, PlayerView, PublicView, Ref,
};
use mtg_bots_contract::vocab::{
    CandKind, Color, DecisionKind, Phase, RelativeSeat, Seat, Section, StackKind, TokenType,
    Vocabulary, Zone,
};
use serde_json::{json, Value};

use crate::fixtures::assert_fixture;
use crate::views::own_list;

const SIDEBOARD_CARD: CardId = CardId(122);
const LANDS: u16 = 20;
const SPELLS: u16 = 4;
const SEARCHED: u16 = 2;
const LAND: CardId = CardId(310);
const SPELL: CardId = CardId(200);
const GRAVE_CARD: CardId = CardId(120);
const TARGET_CARD: CardId = CardId(121);
const SEARCH_A: CardId = CardId(50);
const SEARCH_B: CardId = CardId(51);
const ENCODED_FIXTURE: &str = "encoded_views.json";

/// The environment's key for an object, as `HandleAllocator` sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct EngineId(u32);

/// What every seat can see about an object, and so the handle sort key.
type PublicKey = (u8, u32);

/// One object of the test game, before the seat's handle is known.
struct Seen {
    engine: EngineId,
    card: CardId,
    controller: Seat,
    place: Place,
    counters: Counters,
}

fn player(life: i32) -> PlayerView {
    PlayerView {
        life,
        mana_pool: ManaPool {
            red: 2,
            ..ManaPool::default()
        },
        hand_size: 3,
        library_size: 40,
        spells_cast_this_turn: 1,
        lands_played_this_turn: 1,
        poison: 0,
        energy: 2,
        mulligans: 1,
    }
}

fn battlefield(creature: Option<Creature>, combat: Option<Combat>) -> Place {
    Place::Battlefield {
        tapped: false,
        summoning_sick: false,
        face_down: false,
        creature,
        attached_to: None,
        combat,
    }
}

/// The test game for the play seat. `library_order` is the hidden order of
/// the two library cards a search shows, and `extra_permanents` adds lands
/// to push the token count.
fn seen(library_order: [EngineId; 2], extra_permanents: u32) -> Vec<Seen> {
    let plain = Counters::default();
    let mut objects = vec![
        Seen {
            engine: EngineId(1),
            card: LAND,
            controller: Seat::Play,
            place: battlefield(None, None),
            counters: plain,
        },
        Seen {
            engine: EngineId(2),
            card: SPELL,
            controller: Seat::Play,
            place: Place::Hand,
            counters: plain,
        },
        Seen {
            engine: EngineId(3),
            card: GRAVE_CARD,
            controller: Seat::Draw,
            place: Place::Graveyard,
            counters: plain,
        },
        Seen {
            engine: EngineId(4),
            card: GRAVE_CARD,
            controller: Seat::Draw,
            place: Place::Graveyard,
            counters: plain,
        },
        Seen {
            engine: EngineId(5),
            card: TARGET_CARD,
            controller: Seat::Draw,
            place: Place::Graveyard,
            counters: plain,
        },
        Seen {
            engine: EngineId(6),
            card: GRAVE_CARD,
            controller: Seat::Draw,
            place: Place::Graveyard,
            counters: Counters { other: 1, ..plain },
        },
        Seen {
            engine: EngineId(7),
            card: CardId(150),
            controller: Seat::Draw,
            place: battlefield(
                Some(Creature {
                    power: 3,
                    toughness: 3,
                    damage: 1,
                }),
                Some(Combat::Attacking(Ref::Player(Seat::Play))),
            ),
            counters: Counters {
                plus_one: 1,
                ..plain
            },
        },
    ];
    let library = [(EngineId(20), SEARCH_A), (EngineId(21), SEARCH_B)];
    for engine in library_order {
        let card = library
            .iter()
            .find(|(key, _)| *key == engine)
            .map(|(_, card)| *card)
            .expect("a library card");
        objects.push(Seen {
            engine,
            card,
            controller: Seat::Play,
            place: Place::Library { position: None },
            counters: plain,
        });
    }
    for extra in 0..extra_permanents {
        objects.push(Seen {
            engine: EngineId(100 + extra),
            card: CardId(1000 + extra),
            controller: Seat::Play,
            place: battlefield(None, None),
            counters: plain,
        });
    }
    objects
}

fn public_key(object: &Seen) -> PublicKey {
    (object.place.zone().code(), object.card.0)
}

struct Game {
    view: PublicView,
    handles: Vec<(EngineId, Handle)>,
}

impl Game {
    fn handle(&self, engine: u32) -> Handle {
        self.handles
            .iter()
            .find(|(key, _)| *key == EngineId(engine))
            .map(|(_, handle)| *handle)
            .expect("a seen object")
    }
}

fn game(objects: Vec<Seen>) -> Game {
    let mut allocator = HandleAllocator::default();
    let sightings: Vec<Sighting<EngineId, PublicKey>> = objects
        .iter()
        .map(|object| Sighting {
            engine: object.engine,
            public: public_key(object),
        })
        .collect();
    let handles = allocator.observe(&sightings);
    let views = objects
        .iter()
        .zip(&handles)
        .map(|(object, handle)| ObjectView {
            handle: *handle,
            card: object.card,
            controller: object.controller,
            owner: object.controller,
            is_token: false,
            is_land: object.card == LAND,
            transformed: false,
            counters: object.counters,
            chosen_color: (object.card == LAND).then_some(Color::Red),
            has_linked_effect: false,
            place: object.place.clone(),
        })
        .collect::<Vec<ObjectView>>();
    let list = DeckList::new(
        [
            (LAND, LANDS),
            (SPELL, SPELLS),
            (SEARCH_A, SEARCHED),
            (SEARCH_B, SEARCHED),
        ],
        [(SIDEBOARD_CARD, 1)],
    )
    .expect("a narrow list");
    let accounted = views
        .iter()
        .filter(|object| {
            object.controller == Seat::Play && !matches!(object.place, Place::Library { .. })
        })
        .map(|object| (Section::Main, object.card))
        .filter(|(section, card)| list.count(*section, *card) > 0)
        .collect::<Vec<_>>();
    let own_list = own_list(&list, &accounted);
    let mut opponent_revealed = RevealedCards::default();
    opponent_revealed.observe(
        views
            .iter()
            .filter(|object| object.owner == Seat::Draw)
            .map(|object| object.card),
    );
    let view = PublicView {
        seat: Seat::Play,
        turn: 3,
        turns_remaining: 147,
        phase: Phase::PrecombatMain,
        active_player: Seat::Play,
        priority: Seat::Play,
        players: [player(18), player(20)],
        objects: views,
        own_list,
        opponent_revealed,
        prefix: vec![],
    };
    Game {
        view,
        handles: objects
            .iter()
            .map(|object| object.engine)
            .zip(handles)
            .collect(),
    }
}

fn candidate(kind: CandKind, refs: [Option<Ref>; 2], values: CandidateValues) -> Candidate {
    Candidate {
        kind,
        card: None,
        refs,
        values,
    }
}

fn ability(game: &Game, index: u16) -> Candidate {
    let values = CandidateValues {
        ability: Some(index),
        ..CandidateValues::default()
    };
    candidate(
        CandKind::ActivateAbility,
        [Some(Ref::Object(game.handle(1))), None],
        values,
    )
}

/// The candidates in engine order: the land's two abilities, a reanimation
/// target in the opponent's graveyard, the two cards a search shows, and
/// passing priority.
fn point(game: &Game, search_first: u32) -> DecisionPoint {
    let search_second = if search_first == 20 { 21 } else { 20 };
    let target = |engine| {
        candidate(
            CandKind::TargetObject,
            [Some(Ref::Object(game.handle(engine))), None],
            CandidateValues::default(),
        )
    };
    DecisionPoint {
        kind: DecisionKind::PriorityAction,
        candidates: vec![
            ability(game, 1),
            target(search_first),
            candidate(
                CandKind::PassPriority,
                [None, None],
                CandidateValues::default(),
            ),
            target(5),
            ability(game, 0),
            target(search_second),
        ],
    }
}

fn encoded(library_order: [EngineId; 2], search_first: u32) -> (Game, DecisionPoint, ObsRow) {
    let game = game(seen(library_order, 0));
    let mut point = point(&game, search_first);
    canonicalize(&game.view, &mut point).expect("the point canonicalizes");
    let row = encode(&game.view, &point).expect("the view encodes");
    (game, point, row)
}

fn token_type(row: &ObsRow, index: usize) -> i32 {
    row.tokens()[index].cat[cat_slot::TOKEN_TYPE]
}

#[test]
fn hidden_order_does_not_change_the_encoding() {
    let (_, _, first) = encoded([EngineId(20), EngineId(21)], 20);
    let (_, _, second) = encoded([EngineId(21), EngineId(20)], 21);
    assert_eq!(first, second);
    let bytes = |row: &ObsRow| format!("{row:?}");
    assert_eq!(bytes(&first), bytes(&second));
}

#[test]
fn view_object_order_does_not_change_the_encoding() {
    let (game, point, row) = encoded([EngineId(20), EngineId(21)], 20);
    let mut reversed = game.view.clone();
    reversed.objects.reverse();
    assert_eq!(encode(&reversed, &point).expect("the view encodes"), row);
}

#[test]
fn plain_graveyard_cards_group_and_referenced_ones_stay_objects() {
    let (game, point, row) = encoded([EngineId(20), EngineId(21)], 20);
    let groups: Vec<_> = row
        .tokens()
        .iter()
        .filter(|token| token.cat[cat_slot::TOKEN_TYPE] == i32::from(TokenType::Group.code()))
        .collect();
    assert_eq!(groups.len(), 1);
    assert_eq!(
        groups[0].cat[cat_slot::CARD_ID],
        i32::try_from(GRAVE_CARD.0).expect("small")
    );
    assert_eq!(groups[0].num[num_slot::COUNT], 2.0 / 4.0);
    let target = point
        .candidates
        .iter()
        .position(|candidate| candidate.refs[0] == Some(Ref::Object(game.handle(5))))
        .expect("listed");
    let index = usize::from(row.candidates()[target].refs[0].expect("a reference").0);
    assert_eq!(token_type(&row, index), i32::from(TokenType::Object.code()));
    assert_eq!(
        row.tokens()[index].cat[cat_slot::ZONE],
        i32::from(Zone::Graveyard.code())
    );
    let with_counter = row
        .tokens()
        .iter()
        .filter(|token| token.cat[cat_slot::TOKEN_TYPE] == i32::from(TokenType::Object.code()))
        .filter(|token| token.cat[cat_slot::CARD_ID] == i32::try_from(GRAVE_CARD.0).expect("small"))
        .count();
    assert_eq!(
        with_counter, 1,
        "a graveyard card with a counter is an object token"
    );
}

#[test]
fn two_abilities_of_one_permanent_encode_differently() {
    let (_, _, row) = encoded([EngineId(20), EngineId(21)], 20);
    let abilities: Vec<_> = row
        .candidates()
        .iter()
        .filter(|candidate| candidate.kind == CandKind::ActivateAbility)
        .collect();
    assert_eq!(abilities.len(), 2);
    assert_eq!(abilities[0].refs, abilities[1].refs);
    assert_eq!(abilities[0].num[cand_num_slot::ABILITY_INDEX], 1.0);
    assert_eq!(abilities[1].num[cand_num_slot::ABILITY_INDEX], 2.0);
}

#[test]
fn the_global_and_object_slots_follow_the_view() {
    let (_, _, row) = encoded([EngineId(20), EngineId(21)], 20);
    let global = &row.tokens()[0];
    assert_eq!(
        global.cat[cat_slot::PHASE],
        i32::from(Phase::PrecombatMain.code())
    );
    assert_eq!(
        global.num[num_slot::TURN],
        3.0 / num_slot::SCALES[num_slot::TURN]
    );
    let attacker = row
        .tokens()
        .iter()
        .find(|token| token.cat[cat_slot::CARD_ID] == 150)
        .expect("the attacking creature has a token");
    assert_eq!(
        attacker.cat[cat_slot::LINK_SECOND],
        i32::from(TokenIndex(1).0),
        "it attacks the observing seat"
    );
    assert_eq!(attacker.num[num_slot::IS_CREATURE], 1.0);
    let land = row
        .tokens()
        .iter()
        .find(|token| token.cat[cat_slot::CARD_ID] == i32::try_from(LAND.0).expect("small"))
        .expect("a land");
    assert_eq!(
        land.cat[cat_slot::CHOSEN_COLOR],
        i32::from(Color::Red.code())
    );
    assert_eq!(land.cat[cat_slot::LINK], NO_REF);
    assert_eq!(land.num[num_slot::IS_CREATURE], 0.0);
}

#[test]
fn a_player_reference_resolves_to_that_player_token() {
    let game = game(seen([EngineId(20), EngineId(21)], 0));
    let mut point = DecisionPoint {
        kind: DecisionKind::Target,
        candidates: vec![
            candidate(
                CandKind::TargetPlayer,
                [Some(Ref::Player(Seat::Draw)), None],
                CandidateValues::default(),
            ),
            candidate(
                CandKind::TargetPlayer,
                [Some(Ref::Player(Seat::Play)), None],
                CandidateValues::default(),
            ),
        ],
    };
    canonicalize(&game.view, &mut point).expect("canonical");
    let row = encode(&game.view, &point).expect("encodes");
    assert_eq!(row.candidates()[0].refs[0], Some(TokenIndex(1)));
    assert_eq!(row.candidates()[1].refs[0], Some(TokenIndex(2)));
    assert_eq!(point.candidates[0].refs[0], Some(Ref::Player(Seat::Play)));
}

#[test]
fn a_point_out_of_canonical_order_fails_to_encode() {
    let game = game(seen([EngineId(20), EngineId(21)], 0));
    let point = point(&game, 20);
    assert!(matches!(
        encode(&game.view, &point),
        Err(ContractError::NotCanonical { .. })
    ));
}

#[test]
fn identical_candidates_and_unknown_handles_fail() {
    let game = game(seen([EngineId(20), EngineId(21)], 0));
    let pass = candidate(
        CandKind::PassPriority,
        [None, None],
        CandidateValues::default(),
    );
    let mut twice = DecisionPoint {
        kind: DecisionKind::PriorityAction,
        candidates: vec![pass.clone(), pass],
    };
    assert!(matches!(
        canonicalize(&game.view, &mut twice),
        Err(ContractError::DuplicateCandidate { .. })
    ));
    let stray = candidate(
        CandKind::TargetObject,
        [Some(Ref::Object(Handle(999))), None],
        CandidateValues::default(),
    );
    let mut unknown = DecisionPoint {
        kind: DecisionKind::Target,
        candidates: vec![stray],
    };
    assert!(matches!(
        canonicalize(&game.view, &mut unknown),
        Err(ContractError::UnknownHandle { handle: 999 })
    ));
}

#[test]
fn deck_tokens_follow_the_groups_main_deck_then_sideboard_then_revealed() {
    let (_, _, row) = encoded([EngineId(20), EngineId(21)], 20);
    let deck_code = i32::from(TokenType::Deck.code());
    let decks: Vec<_> = row
        .tokens()
        .iter()
        .filter(|token| token.cat[cat_slot::TOKEN_TYPE] == deck_code)
        .collect();
    let keys: Vec<(i32, i32, i32)> = decks
        .iter()
        .map(|token| {
            (
                token.cat[cat_slot::OWNER],
                token.cat[cat_slot::SECTION],
                token.cat[cat_slot::CARD_ID],
            )
        })
        .collect();
    let agent = i32::from(RelativeSeat::Myself.code());
    let opponent = i32::from(RelativeSeat::Opponent.code());
    let main = i32::from(Section::Main.code());
    let sideboard = i32::from(Section::Sideboard.code());
    let code = |card: CardId| i32::try_from(card.0).expect("small");
    assert_eq!(
        keys,
        [
            (agent, main, code(SEARCH_A)),
            (agent, main, code(SEARCH_B)),
            (agent, main, code(SPELL)),
            (agent, main, code(LAND)),
            (agent, sideboard, code(SIDEBOARD_CARD)),
            (opponent, 0, code(GRAVE_CARD)),
            (opponent, 0, code(TARGET_CARD)),
            (opponent, 0, 150),
        ]
    );
    let scale = num_slot::SCALES[num_slot::LIST_COUNT];
    let land = decks[3];
    assert_eq!(land.num[num_slot::LIST_COUNT], f32::from(LANDS) / scale);
    assert_eq!(
        land.num[num_slot::UNSEEN_MAIN_COUNT],
        f32::from(LANDS - 1) / scale,
        "the land on the battlefield is accounted for"
    );
    assert_eq!(
        decks[0].num[num_slot::UNSEEN_MAIN_COUNT],
        f32::from(SEARCHED) / scale,
        "a library card the search shows is still in the library, so it is still unseen"
    );
    assert_eq!(
        decks[4].num[num_slot::AVAILABLE_SIDEBOARD_COUNT],
        1.0 / scale
    );
    assert_eq!(decks[4].num[num_slot::UNSEEN_MAIN_COUNT], 0.0);
    assert_eq!(
        decks[5].num[num_slot::REVEALED_COPIES],
        3.0 / scale,
        "three graveyard copies were seen at once"
    );
    let last_deck = row
        .tokens()
        .iter()
        .rposition(|token| token.cat[cat_slot::TOKEN_TYPE] == deck_code);
    assert_eq!(last_deck, Some(row.tokens().len() - 1), "no prefix follows");
}

#[test]
fn a_stack_object_targeting_a_graveyard_card_keeps_it_an_object() {
    let mut game = game(seen([EngineId(20), EngineId(21)], 0));
    let target = game.handle(3);
    game.view.objects.push(ObjectView {
        handle: Handle(500),
        card: CardId(60),
        controller: Seat::Draw,
        owner: Seat::Draw,
        is_token: false,
        is_land: false,
        transformed: false,
        counters: Counters::default(),
        chosen_color: None,
        has_linked_effect: false,
        place: Place::Stack {
            kind: StackKind::Spell,
            position: 0,
            first_target: Some(Ref::Object(target)),
        },
    });
    let mut point = DecisionPoint {
        kind: DecisionKind::YesNo,
        candidates: vec![
            candidate(CandKind::No, [None, None], CandidateValues::default()),
            candidate(CandKind::Yes, [None, None], CandidateValues::default()),
        ],
    };
    canonicalize(&game.view, &mut point).expect("canonical");
    let row = encode(&game.view, &point).expect("encodes");
    let spell = row
        .tokens()
        .iter()
        .find(|token| token.cat[cat_slot::CARD_ID] == 60)
        .expect("the spell has a token");
    let linked = usize::try_from(spell.cat[cat_slot::LINK]).expect("a real token");
    assert_eq!(
        token_type(&row, linked),
        i32::from(TokenType::Object.code())
    );
    assert_eq!(point.candidates[0].kind, CandKind::Yes);
}

fn row_json(row: &ObsRow) -> Value {
    json!({
        "tokens": row.tokens().iter().map(|token| json!({"cat": token.cat.to_vec(), "num": token.num.to_vec()})).collect::<Vec<_>>(),
        "candidates": row.candidates().iter().map(|candidate| json!({
            "kind": candidate.kind.name(),
            "card": candidate.card_code(),
            "refs": candidate.refs.map(TokenIndex::code).to_vec(),
            "num": candidate.num.to_vec(),
        })).collect::<Vec<_>>(),
    })
}

/// Pins the reference encoder's output for the test views, so an encoder
/// change shows up as a fixture diff.
#[test]
fn the_reference_encodings_match_the_fixture() {
    let (_, _, row) = encoded([EngineId(20), EngineId(21)], 20);
    let text = serde_json::to_string_pretty(&json!({ "rows": [row_json(&row)] }))
        .expect("serializes")
        + "\n";
    assert_fixture(ENCODED_FIXTURE, text.as_bytes());
}
