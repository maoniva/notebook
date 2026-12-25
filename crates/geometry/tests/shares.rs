use geometry::{share_of_the_way, share_of_the_way_in_ten_thousandths};

#[test]
fn a_share_of_the_way_goes_evenly_from_one_number_to_the_other_and_rounds_halves_up() {
    assert_eq!(share_of_the_way(40, 360, 0), 40);
    assert_eq!(share_of_the_way(40, 360, 5000), 200);
    assert_eq!(share_of_the_way(40, 360, 10000), 360);
    assert_eq!(share_of_the_way(0, 255, 5000), 128);
    assert_eq!(share_of_the_way(300, 200, 2500), 275);
}

#[test]
fn a_share_past_the_whole_goes_no_further_than_the_end() {
    assert_eq!(share_of_the_way(40, 360, 12000), 360);
}

#[test]
fn a_share_of_the_way_in_ten_thousandths_is_not_rounded() {
    assert_eq!(share_of_the_way_in_ten_thousandths(3, 4, 4999), 34_999);
    assert_eq!(share_of_the_way(3, 4, 4999), 3);
}
