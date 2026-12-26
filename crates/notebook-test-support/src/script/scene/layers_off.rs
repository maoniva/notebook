use interface_kit::{LayerKind, LayersOff};
use notebook_app::LAYER_KIND_NAMES;

use crate::script::words::Values;

const EVERY_KIND: &str = "every kind";

pub(super) fn read_layers_off(values: &mut Values<'_>) -> Result<LayersOff, String> {
    if values.next_is("every") {
        for word in EVERY_KIND.split(' ') {
            values.exactly(word)?;
        }
        return Ok(LayersOff::EVERY_KIND);
    }
    Ok(LayersOff::TAKEN_OFF.and(&read_layer_kinds(values)?))
}

pub(super) fn read_layer_kinds(values: &mut Values<'_>) -> Result<Vec<LayerKind>, String> {
    values.list(|values| values.one_of("a kind of layer", LAYER_KIND_NAMES))
}
