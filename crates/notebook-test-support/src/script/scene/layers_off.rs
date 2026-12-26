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
    Ok(LayersOff::TAKEN_OFF.and(&read_layer_kinds(
        values,
        "a kind of layer",
        LAYER_KIND_NAMES,
    )?))
}

pub(super) fn read_layers_on(values: &mut Values<'_>) -> Result<Vec<LayerKind>, String> {
    let taken_off: Vec<(&str, LayerKind)> = (LAYER_KIND_NAMES.iter().copied())
        .filter(|(_, kind)| LayersOff::TAKEN_OFF.holds(*kind))
        .collect();
    let names: Vec<&str> = taken_off.iter().map(|(name, _)| *name).collect();
    let (last, others) = names
        .split_last()
        .ok_or("the kit has no kind of layer off")?;
    let what = format!(
        "a kind of layer the kit has off, {} or {last}",
        others.join(", ")
    );
    read_layer_kinds(values, &what, &taken_off)
}

fn read_layer_kinds(
    values: &mut Values<'_>,
    what: &str,
    kinds: &[(&str, LayerKind)],
) -> Result<Vec<LayerKind>, String> {
    values.list(|values| values.one_of(what, kinds))
}
