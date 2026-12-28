use host_macos::MenuByControl;

const ON_A_TALL_SCREEN: MenuByControl = MenuByControl {
    control_top: 500.0,
    control_foot: 472.0,
    gap: 6.0,
    menu_height: 150.0,
    screen_foot: 0.0,
    screen_top: 875.0,
};

#[test]
fn a_menu_s_top_goes_the_gap_below_its_control() {
    assert!((ON_A_TALL_SCREEN.menu_top() - 466.0).abs() < 0.001);
}

#[test]
fn a_menu_goes_above_a_control_at_the_foot_of_the_screen() {
    let at_the_foot = MenuByControl {
        control_top: 60.0,
        control_foot: 32.0,
        ..ON_A_TALL_SCREEN
    };
    assert!((at_the_foot.menu_top() - 216.0).abs() < 0.001);
}

#[test]
fn a_menu_with_room_on_neither_side_starts_below_its_control() {
    let taller_than_the_screen = MenuByControl {
        menu_height: 900.0,
        ..ON_A_TALL_SCREEN
    };
    assert!((taller_than_the_screen.menu_top() - 466.0).abs() < 0.001);
}
