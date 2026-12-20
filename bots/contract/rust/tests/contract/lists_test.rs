use mtg_bots_contract::constants::LIST_MAX_TOKENS;
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::lists::{
    DeckEntry, DeckList, ListCopies, OwnList, Remaining, RevealedCards,
};
use mtg_bots_contract::vocab::Section;

const GRAPESHOT: CardId = CardId(40);
const EMPTY_THE_WARRENS: CardId = CardId(41);
const RITUAL: CardId = CardId(42);
const MOUNTAIN: CardId = CardId(43);
const FIRST_SPREAD_CARD: u32 = 100;

fn storm_list() -> DeckList {
    DeckList::new(
        [(RITUAL, 4), (GRAPESHOT, 1), (MOUNTAIN, 55)],
        [(GRAPESHOT, 2), (EMPTY_THE_WARRENS, 1)],
    )
    .expect("a narrow list")
}

/// The copies of `storm_list`, keyed by their position in it: main deck
/// copies first, then the sideboard.
fn storm_copies() -> ListCopies<usize> {
    let main = [(RITUAL, 4), (GRAPESHOT, 1), (MOUNTAIN, 55)].map(|entry| (Section::Main, entry));
    let sideboard =
        [(GRAPESHOT, 2), (EMPTY_THE_WARRENS, 1)].map(|entry| (Section::Sideboard, entry));
    let copies = main
        .into_iter()
        .chain(sideboard)
        .flat_map(|(section, (card, count))| (0..count).map(move |_| (section, card)))
        .enumerate()
        .map(|(key, (section, card))| (key, section, card));
    ListCopies::new(copies).expect("a narrow list")
}

/// The keys of the copies of `card` in `section`.
fn keys(copies: &ListCopies<usize>, section: Section, card: CardId) -> Vec<usize> {
    let mut found = vec![];
    copies.tally(|key, in_section| {
        found.push((*key, in_section));
        false
    });
    found
        .into_iter()
        .filter(|(key, in_section)| *in_section == section && card_at(*key) == card)
        .map(|(key, _)| key)
        .collect()
}

/// The card of the copy with `key` in `storm_copies`.
fn card_at(key: usize) -> CardId {
    const ORDER: [(CardId, usize); 5] = [
        (RITUAL, 4),
        (GRAPESHOT, 1),
        (MOUNTAIN, 55),
        (GRAPESHOT, 2),
        (EMPTY_THE_WARRENS, 1),
    ];
    let mut start = 0;
    for (card, count) in ORDER {
        if key < start + count {
            return card;
        }
        start += count;
    }
    CardId::UNKNOWN
}

fn entry(list: &OwnList, section: Section, card: CardId) -> DeckEntry {
    *list
        .entries()
        .iter()
        .find(|entry| entry.card == card && entry.remaining.section() == section)
        .expect("the list has the entry")
}

#[test]
fn the_same_multiset_in_any_print_order_is_one_list() {
    let printed = DeckList::new(
        [
            (MOUNTAIN, 50),
            (RITUAL, 2),
            (GRAPESHOT, 1),
            (RITUAL, 2),
            (MOUNTAIN, 5),
        ],
        [(EMPTY_THE_WARRENS, 1), (GRAPESHOT, 2)],
    )
    .expect("a narrow list");
    assert_eq!(printed, storm_list());
    let order: Vec<(Section, CardId)> = printed
        .entries()
        .map(|(section, card, _)| (section, card))
        .collect();
    assert_eq!(
        order,
        [
            (Section::Main, GRAPESHOT),
            (Section::Main, RITUAL),
            (Section::Main, MOUNTAIN),
            (Section::Sideboard, GRAPESHOT),
            (Section::Sideboard, EMPTY_THE_WARRENS),
        ]
    );
}

#[test]
fn a_list_wider_than_its_segment_is_rejected_before_a_game() {
    let spread = |count: usize, start: u32| {
        (start..start + u32::try_from(count).expect("small")).map(|id| (CardId(id), 1))
    };
    let main_cards = LIST_MAX_TOKENS - 15;
    let fits = DeckList::new(
        spread(main_cards, FIRST_SPREAD_CARD),
        spread(15, FIRST_SPREAD_CARD + 1000),
    );
    assert!(fits.is_ok());
    let wide = DeckList::new(
        spread(main_cards + 1, FIRST_SPREAD_CARD),
        spread(15, FIRST_SPREAD_CARD + 1000),
    );
    assert!(matches!(
        wide,
        Err(ContractError::ListTooWide { entries, max }) if entries == LIST_MAX_TOKENS + 1 && max == LIST_MAX_TOKENS
    ));
}

#[test]
fn an_entry_needs_a_named_card_and_a_copy() {
    for main in [[(GRAPESHOT, 0)], [(CardId::UNKNOWN, 1)], [(CardId::PAD, 1)]] {
        assert!(matches!(
            DeckList::new(main, []),
            Err(ContractError::BadListEntry { .. })
        ));
    }
}

#[test]
fn the_copies_build_the_list() {
    assert_eq!(storm_copies().list(), &storm_list());
}

#[test]
fn two_copies_with_one_key_are_rejected() {
    let copies = [(0, Section::Main, RITUAL), (0, Section::Main, RITUAL)];
    assert!(matches!(
        ListCopies::new(copies),
        Err(ContractError::DuplicateListCopy)
    ));
}

#[test]
fn nothing_is_accounted_for_at_the_start() {
    let list = storm_copies().tally(|_, _| false);
    assert_eq!(list.entries().len(), 5);
    assert_eq!(
        entry(&list, Section::Main, RITUAL).remaining,
        Remaining::UnseenMain(4)
    );
    assert_eq!(
        entry(&list, Section::Sideboard, GRAPESHOT).remaining,
        Remaining::AvailableSideboard(2)
    );
}

#[test]
fn every_seen_main_copy_leaves_the_unseen_count() {
    let copies = storm_copies();
    let rituals = keys(&copies, Section::Main, RITUAL);
    assert_eq!(rituals.len(), 4);
    let seen = &rituals[..2];
    let tally = copies.tally(|key, _| seen.contains(key));
    let ritual = entry(&tally, Section::Main, RITUAL);
    assert_eq!(ritual.list_count, 4);
    assert_eq!(ritual.remaining, Remaining::UnseenMain(2));
}

/// A wished sideboard copy counts against the sideboard, and the main deck's
/// Grapeshot never moves.
#[test]
fn a_wished_copy_counts_against_its_section() {
    let copies = storm_copies();
    let wished = keys(&copies, Section::Sideboard, GRAPESHOT)[0];
    let tally = copies.tally(|key, _| *key == wished);
    assert_eq!(
        entry(&tally, Section::Sideboard, GRAPESHOT).remaining,
        Remaining::AvailableSideboard(1)
    );
    assert_eq!(
        entry(&tally, Section::Main, GRAPESHOT).remaining,
        Remaining::UnseenMain(1)
    );
}

#[test]
fn repeated_wishes_empty_the_sideboard_entry_and_never_go_below_zero() {
    let copies = storm_copies();
    let tally = copies.tally(|_, section| section == Section::Sideboard);
    assert_eq!(
        entry(&tally, Section::Sideboard, GRAPESHOT).remaining,
        Remaining::AvailableSideboard(0)
    );
    assert_eq!(
        entry(&tally, Section::Sideboard, EMPTY_THE_WARRENS).remaining,
        Remaining::AvailableSideboard(0)
    );
    let everything = copies.tally(|_, _| true);
    assert!(everything.entries().iter().all(|entry| matches!(
        entry.remaining,
        Remaining::UnseenMain(0) | Remaining::AvailableSideboard(0)
    )));
}

#[test]
fn revealed_copies_are_the_most_seen_at_once() {
    let mut revealed = RevealedCards::default();
    revealed.observe([RITUAL, RITUAL, CardId::UNKNOWN]);
    revealed.observe([RITUAL]);
    revealed.observe([GRAPESHOT, RITUAL]);
    let entries: Vec<(CardId, u16)> = revealed.entries().collect();
    assert_eq!(entries, [(GRAPESHOT, 1), (RITUAL, 2)]);
}
