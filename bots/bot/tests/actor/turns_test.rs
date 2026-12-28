use mtg_bot::turns::{game_turn, seat_turn};
use mtg_bots_contract::vocab::Seat;

#[test]
fn a_game_turn_maps_to_the_turn_of_each_seat() {
    let table = [
        (1, 1, 0),
        (2, 1, 1),
        (3, 2, 1),
        (4, 2, 2),
        (5, 3, 2),
        (6, 3, 3),
    ];
    for (turn, play, draw) in table {
        assert_eq!(seat_turn(Seat::Play, turn), play, "game turn {turn}");
        assert_eq!(seat_turn(Seat::Draw, turn), draw, "game turn {turn}");
    }
}

#[test]
fn a_seat_turn_maps_back_to_its_game_turn() {
    for turn in 1..=8 {
        for seat in [Seat::Play, Seat::Draw] {
            assert_eq!(seat_turn(seat, game_turn(seat, turn)), turn);
        }
    }
    assert_eq!(game_turn(Seat::Play, 2), 3);
    assert_eq!(game_turn(Seat::Draw, 2), 4);
}
