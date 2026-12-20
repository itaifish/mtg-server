use std::fmt::Debug;

use mtg_bots_contract::spec::spec;
use mtg_bots_contract::vocab::{
    CandKind, Color, CombatRole, DecisionKind, Mode, Phase, RelativeSeat, Seat, SeatSlot, Section,
    StackKind, TokenType, Vocabulary, Zone,
};

fn check<V: Vocabulary + PartialEq + Debug>() {
    let listed = spec()
        .vocabularies
        .get(V::KEY)
        .unwrap_or_else(|| panic!("schema.json has vocabulary {}", V::KEY));
    assert_eq!(V::NAMES, listed.names.as_slice(), "{}", V::KEY);
    assert!(
        listed.names.len() <= listed.capacity,
        "{} is over capacity",
        V::KEY
    );
    for value in V::ALL {
        assert_eq!(V::from_code(value.code()).expect("a listed code"), *value);
        assert_eq!(V::from_name(value.name()).expect("a listed name"), *value);
    }
    let spare = u8::try_from(listed.names.len()).expect("vocabularies are small");
    assert!(V::from_code(spare).is_err());
}

#[test]
fn every_vocabulary_matches_schema_json() {
    check::<Seat>();
    check::<SeatSlot>();
    check::<RelativeSeat>();
    check::<TokenType>();
    check::<Zone>();
    check::<Phase>();
    check::<DecisionKind>();
    check::<CandKind>();
    check::<CombatRole>();
    check::<StackKind>();
    check::<Color>();
    check::<Mode>();
    check::<Section>();
}

#[test]
fn every_vocabulary_in_schema_json_has_an_enum() {
    let keys: Vec<&str> = spec().vocabularies.keys().map(String::as_str).collect();
    let mut known = vec![
        Seat::KEY,
        SeatSlot::KEY,
        RelativeSeat::KEY,
        TokenType::KEY,
        Zone::KEY,
        Phase::KEY,
        DecisionKind::KEY,
        CandKind::KEY,
        CombatRole::KEY,
        StackKind::KEY,
        Color::KEY,
        Mode::KEY,
        Section::KEY,
    ];
    known.sort_unstable();
    assert_eq!(keys, known);
}

#[test]
fn every_vocabulary_has_spare_codes_except_the_closed_ones() {
    const CLOSED: [&str; 3] = [Seat::KEY, SeatSlot::KEY, RelativeSeat::KEY];
    for (key, vocabulary) in &spec().vocabularies {
        if !CLOSED.contains(&key.as_str()) {
            assert!(
                vocabulary.capacity > vocabulary.names.len(),
                "{key} has no spare codes"
            );
        }
    }
}

#[test]
fn seats_are_relative_to_the_observer() {
    assert_eq!(
        RelativeSeat::of(Seat::Draw, Seat::Draw),
        RelativeSeat::Myself
    );
    assert_eq!(
        RelativeSeat::of(Seat::Play, Seat::Draw),
        RelativeSeat::Opponent
    );
    assert_eq!(Seat::Play.opponent(), Seat::Draw);
    assert_eq!(SeatSlot::from(Seat::Draw).code(), Seat::Draw.code() + 1);
}
