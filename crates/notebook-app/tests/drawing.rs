use drawing::DisplayItem;
use host_contract::{Modifiers, PointerPhase};
use interface_kit::LayersOff;

use notebook_app::NotebookApp;
use notebook_drawing::glyph_run_label;
use notebook_test_support::{Recipe, drawn_items};

use crate::support::{
    WINDOW, WINDOW_SHOWING_THE_LAST_TWO_BLOCKS, items_in_groups, mouse, open_small_library,
    open_small_library_with, place_in_small_library, places, type_key,
};

#[test]
fn drawing_the_same_state_twice_gives_the_same_frame_and_changes_neither_model() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.set_window_focus(true);
    host.refresh();
    host.send_pointer(mouse(PointerPhase::Down, 100.0, 100.0));
    host.send_pointer(mouse(PointerPhase::Move, 300.0, 200.0));
    host.send_pointer(mouse(PointerPhase::Up, 300.0, 200.0));
    let shown = host.refresh().expect("the drag asks for a frame").clone();
    assert!(
        host.app().drawn_toolbar().is_some(),
        "the toolbar shows over the dragged selection"
    );
    let model = host.app().interface_model();
    let loaded = host.app().loaded_blocks();

    let first = host.force_frame().clone();
    let second = host.force_frame().clone();

    assert_eq!(drawn_items(&first), drawn_items(&shown));
    assert_eq!(drawn_items(&second), drawn_items(&shown));
    assert_eq!(host.app().interface_model(), model);
    assert_eq!(host.app().loaded_blocks(), loaded);
}

#[test]
fn an_app_given_no_switch_draws_only_the_blocks_that_show_and_one_whose_notes_are_a_layer_draws_past_them()
 {
    let blocks_drawn = |change: fn(NotebookApp) -> NotebookApp| {
        let (mut host, _library_folder) =
            open_small_library_with(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS, change);
        host.refresh();
        let drawn = items_in_groups(host.force_frame());
        let labels: Vec<u128> = drawn
            .iter()
            .filter_map(|(item, _)| match item {
                DisplayItem::GlyphRun(run) => run.label,
                _ => None,
            })
            .collect();
        (Recipe::SMALL.content().blocks.iter())
            .map(|note_block| note_block.block.id())
            .filter(|block| labels.contains(&glyph_run_label(*block)))
            .map(place_in_small_library)
            .collect::<Vec<_>>()
    };

    assert_eq!(blocks_drawn(|app| app), [34, 35]);
    assert_eq!(
        blocks_drawn(|app| app.with_layers_off(LayersOff::NONE)),
        [31, 33, 34, 35]
    );
}

#[test]
fn the_frame_after_a_key_draws_again_only_the_block_typed_in() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.set_window_focus(true);
    host.refresh();
    let drawn_at_first = places(host.app().blocks_drawn_again());

    type_key(&mut host, "n", Modifiers::NONE);

    let caret = host
        .app()
        .selection()
        .expect("the caret is placed")
        .text()
        .head;
    assert_eq!(drawn_at_first, [34, 35]);
    assert_eq!(place_in_small_library(caret.block), 35);
    assert_eq!(
        places(host.app().blocks_drawn_again()),
        [35],
        "a block drawn again looks like one drawn as it was kept, so only this accessor tells them apart"
    );
}
