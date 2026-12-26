use interface_kit::{LayerKind, LayersOff};
use notebook_app::FrameLayerSwitches;

fn taken_from(words: &[&str]) -> (Result<FrameLayerSwitches, String>, Vec<String>) {
    let mut words: Vec<String> = words.iter().map(|&word| word.to_owned()).collect();
    let switches = FrameLayerSwitches::take_from(&mut words);
    (switches, words)
}

#[test]
fn the_switches_are_taken_out_of_the_words_wherever_they_stand() {
    let (switches, words) = taken_from(&[
        "--layers-off",
        "notebook-view,root",
        "a.sqlite",
        "--straight-through",
        "--band-length",
        "128",
        "--help",
    ]);

    assert_eq!(
        switches,
        Ok(FrameLayerSwitches {
            layers_off: LayersOff::of(&[LayerKind::Root, LayerKind::LeafContent]),
            straight_through: true,
            band_length: Some(128),
        })
    );
    assert_eq!(words, ["a.sqlite", "--help"]);
}

#[test]
fn with_no_switch_every_layer_is_on_and_kept_in_bands_of_the_renderer_s_own_length() {
    let (switches, words) = taken_from(&["a.sqlite"]);

    assert_eq!(
        switches,
        Ok(FrameLayerSwitches {
            layers_off: LayersOff::NONE,
            straight_through: false,
            band_length: None,
        })
    );
    assert_eq!(words, ["a.sqlite"]);
}

#[test]
fn a_switch_with_a_value_it_does_not_take_is_refused() {
    let refusal = |words: &[&str]| taken_from(words).0.unwrap_err();

    assert_eq!(
        refusal(&["--layers-off", "root,sidebar"]),
        "there is no kind of layer named sidebar; the kinds are root, scrolled-content, notebook-view, panes, \
         animations, overlays"
    );
    assert_eq!(refusal(&["--layers-off"]), "--layers-off needs a value");
    assert_eq!(
        refusal(&["--band-length", "0"]),
        "--band-length takes a whole number of points from 1, not 0"
    );
    assert_eq!(
        refusal(&["--layers-off", "notebook-view", "--layers-off", "root"]),
        "--layers-off is given twice; name every kind in one list"
    );
    assert_eq!(
        refusal(&["--straight-through", "--straight-through"]),
        "--straight-through is given twice"
    );
    assert_eq!(
        refusal(&["--band-length", "128", "--band-length", "512"]),
        "--band-length is given twice"
    );
}
