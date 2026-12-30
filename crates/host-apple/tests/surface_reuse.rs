use drawing::FrameSize;
use host_apple::kept_surfaces_to_draw_on;

const fn size(width: u16, height: u16) -> FrameSize {
    FrameSize { width, height }
}

const FADE: FrameSize = size(448, 64);
const TOOLBAR: FrameSize = size(448, 192);

#[test]
fn a_surface_is_drawn_on_the_kept_one_of_its_size_whatever_their_order() {
    assert_eq!(
        kept_surfaces_to_draw_on(&[FADE, TOOLBAR], &[TOOLBAR, FADE]),
        [Some(1), Some(0)]
    );
}

#[test]
fn a_surface_whose_size_changed_takes_the_kept_one_no_other_surface_has_the_size_of() {
    assert_eq!(
        kept_surfaces_to_draw_on(&[FADE, TOOLBAR], &[size(448, 128), FADE]),
        [Some(1), Some(0)]
    );
}

#[test]
fn a_kept_surface_is_drawn_on_once_and_a_surface_with_none_left_is_a_new_one() {
    assert_eq!(
        kept_surfaces_to_draw_on(&[FADE], &[FADE, FADE, TOOLBAR]),
        [Some(0), None, None]
    );
    assert_eq!(kept_surfaces_to_draw_on(&[], &[FADE]), [None]);
    assert_eq!(kept_surfaces_to_draw_on(&[FADE], &[]), []);
}
