use interface_kit::{LayerKind, LayersOff};

use crate::script::words::Values;

const EVERY_KIND: &str = "every kind";

const LAYER_KINDS: &[(&str, LayerKind)] = &[
    ("root", LayerKind::Root),
    ("scrolled content", LayerKind::ScrolledContent),
    ("notebook view", LayerKind::LeafContent),
    ("panes", LayerKind::Pane),
    ("animations", LayerKind::Animation),
    ("overlays", LayerKind::Overlay),
];

pub(super) fn read_layers_off(values: &mut Values<'_>) -> Result<LayersOff, String> {
    if values.next_is("every") {
        for word in EVERY_KIND.split(' ') {
            values.exactly(word)?;
        }
        return Ok(LayersOff::EVERY_KIND);
    }
    let kinds = values.list(|values| values.one_of("a kind of layer", LAYER_KINDS))?;
    Ok(LayersOff::of(&kinds))
}
