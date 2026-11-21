use host::ios::{MOVING_REFRESH_RATES, RefreshRates};

#[test]
fn while_the_notebook_moves_the_iphone_asks_for_120_refreshes_a_second_and_no_fewer_than_80() {
    assert_eq!(
        MOVING_REFRESH_RATES,
        RefreshRates {
            minimum: 80.0,
            maximum: 120.0,
            preferred: 120.0,
        }
    );
}
