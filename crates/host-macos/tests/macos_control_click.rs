use host_contract::PointerButton;
use host_macos::MainButton;

#[test]
fn the_main_button_is_the_primary_one() {
    let mut main_button = MainButton::default();

    assert_eq!(main_button.pressed(false), PointerButton::Primary);
    assert_eq!(main_button.released(), PointerButton::Primary);
}

#[test]
fn the_main_button_pressed_with_control_is_the_secondary_one_until_it_is_released() {
    let mut main_button = MainButton::default();

    assert_eq!(main_button.pressed(true), PointerButton::Secondary);
    assert_eq!(main_button.released(), PointerButton::Secondary);
    assert_eq!(main_button.pressed(false), PointerButton::Primary);
    assert_eq!(main_button.released(), PointerButton::Primary);
}
