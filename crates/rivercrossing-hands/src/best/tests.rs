// SPDX-License-Identifier: GPL-3.0-only

use pretty_assertions::assert_eq;
use rivercrossing_cards::{Card, high_card_draw};
use rstest::rstest;

use super::{NaturalPool, best_hand, grouped_candidate};
use crate::class::HandClass;
use crate::eval::{EvaluatedHand, eval5};
use crate::vectors::joker_vector_rows;

fn cards(codes: &[&str]) -> Vec<Card> {
    codes
        .iter()
        .map(|code| Card::parse(code).expect("the test card code parses"))
        .collect()
}

fn evaluated(codes: &[&str]) -> EvaluatedHand {
    eval5(&cards(codes)).expect("the test hand holds five cards")
}

fn codes_of(cards: &[Card]) -> Vec<String> {
    cards.iter().map(Card::code).collect()
}

fn key(hand: &EvaluatedHand) -> (HandClass, Vec<u8>) {
    (hand.cls(), hand.tiebreak().to_vec())
}

#[test]
fn test_best_hand_empty_pool_is_a_high_card_with_a_zero_count_tiebreak() {
    // Act
    let hand = best_hand(&cards(&[]));

    // Assert
    assert_eq!(hand.cls(), HandClass::HighCard);
    assert_eq!(hand.tiebreak().to_vec(), vec![0]);
    assert_eq!(hand.best5().to_vec(), Vec::<Card>::new());
}

#[test]
fn test_best_hand_one_card_partial_is_high_card_with_its_rank() {
    // Act
    let hand = best_hand(&cards(&["AS"]));

    // Assert
    assert_eq!(hand.cls(), HandClass::HighCard);
    assert_eq!(hand.tiebreak().to_vec(), vec![1, 14]);
    assert_eq!(hand.best5().to_vec(), cards(&["AS"]));
}

#[test]
fn test_best_hand_a_lone_joker_is_an_ace_high_high_card() {
    // Act
    let hand = best_hand(&cards(&["JK"]));

    // Assert
    assert_eq!(hand.cls(), HandClass::HighCard);
    assert_eq!(hand.tiebreak().to_vec(), vec![1, 14]);
    assert_eq!(codes_of(hand.jokers_played_as()), vec!["AC".to_owned()]);
}

#[rstest]
#[case::distinct(&["AS", "KS", "QH", "JD"], HandClass::HighCard, &[4, 14, 13, 12, 11])]
#[case::pair(&["AS", "AD", "QH", "JD"], HandClass::Pair, &[4, 14, 12, 11])]
#[case::two_pair(&["AS", "AD", "QH", "QD"], HandClass::TwoPair, &[4, 14, 12])]
#[case::trips(&["AS", "AD", "AH", "JD"], HandClass::Trips, &[4, 14, 11])]
#[case::quads(&["AS", "AD", "AH", "AC"], HandClass::Quads, &[4, 14])]
fn test_best_hand_four_card_partial_orders_by_class_then_kickers(
    #[case] codes: &[&str],
    #[case] class: HandClass,
    #[case] tiebreak: &[u8],
) {
    // Act
    let hand = best_hand(&cards(codes));

    // Assert
    assert_eq!(hand.cls(), class);
    assert_eq!(hand.tiebreak().to_vec(), tiebreak.to_vec());
    assert_eq!(hand.best5().to_vec(), cards(codes));
}

#[test]
fn test_best_hand_four_naturals_and_a_joker_makes_five() {
    // Act
    let hand = best_hand(&cards(&["AS", "KS", "QS", "JS", "JK"]));

    // Assert
    assert_eq!(hand.cls(), HandClass::RoyalFlush);
    assert_eq!(hand.tiebreak().to_vec(), vec![5]);
    assert_eq!(hand.best5().len(), 5);
    assert_eq!(codes_of(hand.jokers_played_as()), vec!["10S".to_owned()]);
}

#[test]
fn test_best_hand_surplus_jokers_stay_unused() {
    // Act
    let hand = best_hand(&cards(&["10S", "JS", "QS", "KS", "AS", "JK", "JK", "JK"]));

    // Assert
    assert_eq!(hand.cls(), HandClass::RoyalFlush);
    assert_eq!(hand.tiebreak().to_vec(), vec![5]);
    assert_eq!(hand.jokers_played_as().to_vec(), Vec::<Card>::new());
}

#[test]
fn test_best_hand_pool_of_ten_with_three_jokers_matches_the_best_five() {
    // Arrange
    let pool = cards(&["KC", "QC", "2D", "3H", "4S", "5D", "6H", "JK", "JK", "JK"]);
    let best_five = evaluated(&["KC", "QC", "AC", "JC", "10C"]);

    // Act
    let hand = best_hand(&pool);

    // Assert
    assert_eq!(key(&hand), key(&best_five));
    assert_eq!(
        codes_of(hand.jokers_played_as()),
        vec!["AC".to_owned(), "JC".to_owned(), "10C".to_owned()]
    );
}

#[test]
fn test_best_hand_uncapped_pool_returns_five_cards_from_the_pool() {
    // Arrange
    let pool = high_card_draw(7, 30);

    // Act
    let hand = best_hand(&pool);
    let replay = eval5(hand.best5()).expect("the best five holds five cards");

    // Assert
    assert_eq!(hand.best5().len(), 5);
    assert!(hand.best5().iter().all(|card| pool.contains(card)));
    assert_eq!(hand.jokers_played_as().to_vec(), Vec::<Card>::new());
    assert_eq!(key(&replay), key(&hand));
}

#[rstest]
fn test_best_hand_adding_a_card_never_weakens_the_hand(
    #[values(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19)] size: usize,
) {
    // Arrange
    let pool = high_card_draw(20_260_807, 20);
    let smaller = pool.get(..size).expect("the pool holds the prefix");
    let larger = pool
        .get(..size.saturating_add(1))
        .expect("the pool holds the prefix");

    // Act
    let smaller_key = key(&best_hand(smaller));
    let larger_key = key(&best_hand(larger));

    // Assert
    assert!(
        smaller_key <= larger_key,
        "the pool of {size} cards weakened when card {size} arrived"
    );
}

#[rstest]
#[case::six_jokers(Vec::new(), 6)]
#[case::twelve_jokers(cards(&["AS"]), 12)]
fn test_best_hand_never_plays_more_than_five_jokers(
    #[case] naturals: Vec<Card>,
    #[case] joker_count: usize,
) {
    // Arrange
    let mut pool = naturals;
    pool.extend(std::iter::repeat_n(Card::Joker, joker_count));

    // Act
    let hand = best_hand(&pool);

    // Assert
    assert_eq!(hand.cls(), HandClass::FiveOfAKind);
    assert_eq!(hand.tiebreak().to_vec(), vec![5, 14]);
    assert_eq!(hand.best5().len(), 5);
    assert!(hand.jokers_played_as().len() <= 5);
}

#[test]
fn test_best_hand_partial_hand_missing_kicker_ranks_below_a_present_one() {
    // Arrange
    let four_cards = best_hand(&cards(&["AS", "KD", "QH", "JC"]));
    let five_cards = best_hand(&cards(&["AS", "KD", "QH", "JC", "9S"]));

    // Act
    let four_key = key(&four_cards);
    let five_key = key(&five_cards);

    // Assert
    assert_eq!(four_key, (HandClass::HighCard, vec![4, 14, 13, 12, 11]));
    assert_eq!(five_key, (HandClass::HighCard, vec![5, 14, 13, 12, 11, 9]));
    assert!(four_key < five_key);
}

#[test]
fn test_best_hand_card_cap_is_the_callers_slice() {
    // Arrange
    let pool = cards(&["2C", "3D", "5H", "7S", "9C", "10S", "JS", "QS", "KS", "AS"]);
    let cap = pool.get(..5).expect("the pool holds five cards");

    // Act
    let capped = best_hand(cap);
    let whole = best_hand(&pool);

    // Assert
    assert_eq!(
        key(&capped),
        key(&evaluated(&["2C", "3D", "5H", "7S", "9C"]))
    );
    assert_eq!(key(&whole), (HandClass::RoyalFlush, vec![5]));
    assert!(key(&capped) < key(&whole));
}

#[test]
fn test_best_hand_leftover_jokers_fill_the_chosen_shape() {
    // Arrange
    let naturals = cards(&["AS", "AD", "AH", "AC", "KS"]);
    let jokers = cards(&["JK", "JK"]);
    let pool = NaturalPool::new(&naturals);

    // Act
    let hand = grouped_candidate(&pool, &jokers, &[4]).expect("four of a kind is reachable");

    // Assert
    assert_eq!(hand.cls(), HandClass::Quads);
    assert_eq!(hand.tiebreak().to_vec(), vec![5, 14, 13]);
    assert_eq!(
        codes_of(hand.jokers_played_as()),
        vec!["AC".to_owned(), "AD".to_owned()]
    );
    assert_eq!(hand.best5().len(), 5);
}

#[test]
fn test_best_hand_a_straight_completing_rank_already_held_is_not_counted_twice() {
    // Act
    let hand = best_hand(&cards(&["6S", "5S", "4S", "3C", "2S", "JK"]));

    // Assert
    assert_eq!(hand.cls(), HandClass::StraightFlush);
    assert_eq!(hand.tiebreak().to_vec(), vec![5, 6]);
    assert_eq!(codes_of(hand.jokers_played_as()), vec!["3S".to_owned()]);
}

#[test]
fn test_best_hand_five_naturals_of_one_rank_stay_quads() {
    // Act
    let hand = best_hand(&cards(&["9S", "9S", "9S", "9S", "9S"]));

    // Assert
    assert_eq!(hand.cls(), HandClass::Quads);
    assert_eq!(hand.tiebreak().to_vec(), vec![5, 9]);
    assert_eq!(hand.jokers_played_as().to_vec(), Vec::<Card>::new());
}

#[test]
fn test_best_hand_best_five_round_trips_through_serde_json() {
    // Arrange
    let hand = best_hand(&cards(&["10S", "JS", "QS", "KS", "AS"]));
    let text = serde_json::to_string(hand.best5()).expect("the cards serialise");

    // Act
    let round_trip: Vec<Card> = serde_json::from_str(&text).expect("the cards parse");

    // Assert
    assert_eq!(round_trip, hand.best5().to_vec());
}

#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
#[case(3)]
#[case(4)]
#[case(5)]
#[case(6)]
#[case(7)]
#[case(8)]
#[case(9)]
#[case(10)]
#[case(11)]
#[case(12)]
#[case(13)]
#[case(14)]
#[case(15)]
#[case(16)]
#[case(17)]
#[case(18)]
#[case(19)]
#[case(20)]
#[case(21)]
#[case(22)]
#[case(23)]
#[case(24)]
#[case(25)]
#[case(26)]
#[case(27)]
fn test_best_hand_on_five_cards_equals_eval5(#[case] index: usize) {
    // Arrange
    let rows = joker_vector_rows().expect("the committed joker table parses");
    let row = rows.get(index).expect("the table holds the row");

    // Act
    let best = best_hand(row.cards());
    let five = eval5(row.cards()).expect("the row holds five cards");

    // Assert
    assert_eq!(key(&best), key(&five));
}

#[test]
fn test_best_hand_equal_scoring_candidates_keep_the_first() {
    // Act
    let hand = best_hand(&cards(&["9C", "9D", "8H", "7S", "6C", "5D"]));

    // Assert
    assert_eq!(hand.cls(), HandClass::Straight);
    assert_eq!(hand.tiebreak().to_vec(), vec![5, 9]);
    assert_eq!(
        codes_of(hand.best5()),
        codes_of(&cards(&["9D", "8H", "7S", "6C", "5D"]))
    );
}

#[test]
fn test_best_hand_straight_flush_prefers_the_higher_high_card() {
    // Arrange
    // The extra king keeps the best diamond flush off the 6-10 straight, and
    // the diamonds come before the clubs so the plain straight draws mixed
    // suits. Without both, the flush or straight candidate could recreate the
    // 10-high straight flush and hide the straight-flush choice.
    let pool = cards(&[
        "6D", "7D", "8D", "9D", "10D", "5C", "6C", "7C", "8C", "9C", "KD",
    ]);

    // Act
    let hand = best_hand(&pool);

    // Assert
    assert_eq!(hand.cls(), HandClass::StraightFlush);
    assert_eq!(hand.tiebreak().to_vec(), vec![5, 10]);
    assert_eq!(
        codes_of(hand.best5()),
        codes_of(&cards(&["10D", "9D", "8D", "7D", "6D"]))
    );
}

#[test]
fn test_best_hand_equal_straight_flushes_keep_the_first_suit() {
    // Arrange
    let pool = cards(&["5C", "6C", "7C", "8C", "9C", "5D", "6D", "7D", "8D", "9D"]);

    // Act
    let hand = best_hand(&pool);

    // Assert
    assert_eq!(hand.cls(), HandClass::StraightFlush);
    assert_eq!(hand.tiebreak().to_vec(), vec![5, 9]);
    assert_eq!(
        codes_of(hand.best5()),
        codes_of(&cards(&["9C", "8C", "7C", "6C", "5C"]))
    );
}

#[test]
fn test_best_hand_flush_prefers_the_higher_rank_vector() {
    // Arrange
    let pool = cards(&[
        "2C", "3C", "4C", "5C", "7C", "2D", "3D", "4D", "5D", "9D", "KS",
    ]);

    // Act
    let hand = best_hand(&pool);

    // Assert
    assert_eq!(hand.cls(), HandClass::Flush);
    assert_eq!(hand.tiebreak().to_vec(), vec![5, 9, 5, 4, 3, 2]);
}

#[test]
fn test_best_hand_equal_flushes_keep_the_first_suit() {
    // Arrange
    let pool = cards(&["2C", "3C", "4C", "5C", "7C", "2D", "3D", "4D", "5D", "7D"]);

    // Act
    let hand = best_hand(&pool);

    // Assert
    assert_eq!(hand.cls(), HandClass::Flush);
    assert_eq!(
        codes_of(hand.best5()),
        codes_of(&cards(&["7C", "5C", "4C", "3C", "2C"]))
    );
}
