use mtg_bots_contract::spec::spec;
use mtg_bots_contract::vocab::{
    CandKind, CombatRole, DecisionKind, Mode, Phase, RelativeSeat, Seat, SeatSlot, StackKind,
    TokenType, Vocabulary, Zone,
};

fn check<V: Vocabulary + PartialEq + std::fmt::Debug>() {
    let listed = spec()
        .vocabularies
        .get(V::KEY)
        .unwrap_or_else(|| panic!("schema.json has vocabulary {}", V::KEY));
    assert_eq!(V::NAMES, listed.as_slice(), "{}", V::KEY);
    for value in V::ALL {
        assert_eq!(V::from_code(value.code()).expect("a listed code"), *value);
        assert_eq!(V::from_name(value.name()).expect("a listed name"), *value);
        assert_eq!(listed[usize::from(value.code())], value.name());
    }
    let unused = u8::try_from(listed.len()).expect("vocabularies are small");
    assert!(V::from_code(unused).is_err());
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
    check::<Mode>();
}

#[test]
fn reserved_none_codes_decode_to_nothing() {
    assert!(Phase::from_code(0).is_err());
    assert!(CandKind::from_code(0).is_err());
    assert_eq!(Seat::from_code(0).expect("play is code 0"), Seat::Play);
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
