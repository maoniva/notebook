use host_contract::{App, Scrolling};
use interface_kit::{LayerKind, TextLook, View, column, text};
use reactive_values::{CheckSwitch, Readable, derived, set_check_switch};

use crate::bar_segments::type_at;
use crate::left_out_branches::{Change, Values, beside, fill_shade, started};
use crate::view_tree::{frame_at, sized};

fn layer_and_words(values: &Values) -> View<Change> {
    let shade = values.shade_inside;
    let words = derived("shade words", move || "shade ".repeat(shade.get().into()));
    beside(
        values,
        column((
            column((column(()).style(sized(40.0, 20.0)).draw_from(
                shade,
                |shade, context, display_list| {
                    fill_shade(*shade, context, display_list);
                },
            ),))
            .layer(LayerKind::Animation),
            text(TextLook::WORDS, words),
        )),
    )
}

fn display_lists_drawn(switch: CheckSwitch) -> Vec<String> {
    std::thread::spawn(move || {
        let mut app = started(layer_and_words, Scrolling::AppMomentum);
        set_check_switch(switch);
        (["o", "o", "i", "o", "h", "i"].iter().zip(1..))
            .map(|(letter, step)| {
                type_at(&mut app, step * 20, letter);
                format!(
                    "{:?}",
                    app.draw_frame(frame_at(step * 20 + 10)).display_list
                )
            })
            .collect()
    })
    .join()
    .expect("the app draws its frames")
}

#[test]
fn frames_checked_for_missed_reads_draw_what_unchecked_ones_do_around_a_branch_left_out() {
    let checked = display_lists_drawn(CheckSwitch::On);
    let unchecked = display_lists_drawn(CheckSwitch::Off);

    assert_ne!(checked[1], checked[2]);
    assert_eq!(checked, unchecked);
}
