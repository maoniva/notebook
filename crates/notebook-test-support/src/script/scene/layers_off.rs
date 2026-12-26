use interface_kit::LayersOff;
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
    let kinds = values.list(|values| values.one_of("a kind of layer", LAYER_KIND_NAMES))?;
    Ok(LayersOff::of(&kinds))
}
