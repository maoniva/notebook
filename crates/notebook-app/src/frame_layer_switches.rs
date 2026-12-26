use std::ffi::OsString;

use interface_kit::{LayerKind, LayersOff};

const LAYERS_OFF: &str = "--layers-off";
const LAYERS_ON: &str = "--layers-on";
const STRAIGHT_THROUGH: &str = "--straight-through";
const BAND_LENGTH: &str = "--band-length";

/// Each kind of layer by the name a script and a measuring program give it. In a program's words a name's spaces are
/// hyphens, such as `notebook-view`.
pub const LAYER_KIND_NAMES: &[(&str, LayerKind)] = &[
    ("root", LayerKind::Root),
    ("scrolled content", LayerKind::ScrolledContent),
    ("notebook view", LayerKind::LeafContent),
    ("panes", LayerKind::Pane),
    ("animations", LayerKind::Animation),
    ("overlays", LayerKind::Overlay),
];

/// How a program that measures frame layers draws them, taken from its words: the kit's switch, the renderer's switch
/// and the length of a band (`docs/design/frame-layers.md`, "The two switches").
///
/// Only a program built for measuring takes these options; none is a setting of the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameLayerSwitches {
    /// The kinds of layer that are off: those the kit took off its list and those `--layers-off` names, but for those
    /// `--layers-on` names.
    pub layers_off: LayersOff,
    /// Whether every frame is drawn straight through, whatever the renderer keeps.
    pub straight_through: bool,
    /// How long each band of a layer larger than the frame is, in points, or `None` for the renderer's own length.
    pub band_length: Option<u16>,
}

impl FrameLayerSwitches {
    /// The options [`Self::take_from`] takes, for a program's usage.
    pub const USAGE: &str = "[--layers-off <kind>[,<kind>...]] [--layers-on <kind>[,<kind>...]] [--straight-through] [--band-length <points>]";

    /// Takes the options out of a program's `words`, wherever they stand, and leaves the other words in order.
    ///
    /// # Errors
    ///
    /// Says what is wrong when an option lacks its value or is given twice, a kind of layer has another name than those
    /// of [`LAYER_KIND_NAMES`], one kind is named both to turn off and to turn on, or a band's length is no whole number
    /// of points from 1.
    pub fn take_from(words: &mut Vec<String>) -> Result<Self, String> {
        let mut switches = Self::default();
        let mut off: Option<Vec<LayerKind>> = None;
        let mut on: Option<Vec<LayerKind>> = None;
        let mut left = Vec::new();
        let mut given = std::mem::take(words).into_iter();
        while let Some(word) = given.next() {
            match word.as_str() {
                LAYERS_OFF => take_kinds_once(&mut off, LAYERS_OFF, given.next())?,
                LAYERS_ON => take_kinds_once(&mut on, LAYERS_ON, given.next())?,
                STRAIGHT_THROUGH if switches.straight_through => {
                    return Err(format!("{STRAIGHT_THROUGH} is given twice"));
                }
                BAND_LENGTH if switches.band_length.is_some() => {
                    return Err(format!("{BAND_LENGTH} is given twice"));
                }
                STRAIGHT_THROUGH => switches.straight_through = true,
                BAND_LENGTH => {
                    switches.band_length = Some(points_of(&value_of(BAND_LENGTH, given.next())?)?);
                }
                _ => left.push(word),
            }
        }
        let (off, on) = (off.unwrap_or_default(), on.unwrap_or_default());
        if off.iter().any(|kind| on.contains(kind)) {
            return Err(format!("{LAYERS_OFF} and {LAYERS_ON} name the same kind"));
        }
        switches.layers_off = LayersOff::TAKEN_OFF.and(&off).but(&on);
        *words = left;
        Ok(switches)
    }

    /// A program's `arguments` without the options, and the switches, as [`Self::take_from`] takes them.
    ///
    /// # Errors
    ///
    /// As [`Self::take_from`], naming the options, and when an argument is not UTF-8.
    pub fn taken_from_arguments(arguments: Vec<OsString>) -> Result<(Vec<OsString>, Self), String> {
        let mut words = arguments
            .into_iter()
            .map(OsString::into_string)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|word| format!("{} is not UTF-8", word.to_string_lossy()))?;
        let switches = Self::take_from(&mut words)
            .map_err(|why| format!("{why}; its switches are {}", Self::USAGE))?;
        Ok((words.into_iter().map(OsString::from).collect(), switches))
    }
}

fn value_of(option: &str, value: Option<String>) -> Result<String, String> {
    value.ok_or_else(|| format!("{option} needs a value"))
}

fn points_of(length: &str) -> Result<u16, String> {
    length
        .parse()
        .ok()
        .filter(|points| *points > 0)
        .ok_or_else(|| format!("{BAND_LENGTH} takes a whole number of points from 1, not {length}"))
}

fn take_kinds_once(
    kinds: &mut Option<Vec<LayerKind>>,
    option: &str,
    listed: Option<String>,
) -> Result<(), String> {
    if kinds.is_some() {
        return Err(format!(
            "{option} is given twice; name every kind in one list"
        ));
    }
    let named = value_of(option, listed)?
        .split(',')
        .map(kind_named)
        .collect::<Result<Vec<_>, _>>()?;
    *kinds = Some(named);
    Ok(())
}

fn kind_named(word: &str) -> Result<LayerKind, String> {
    let as_word = |name: &str| name.replace(' ', "-");
    LAYER_KIND_NAMES
        .iter()
        .find(|(name, _)| as_word(name) == word)
        .map(|(_, kind)| *kind)
        .ok_or_else(|| {
            let known: Vec<String> = LAYER_KIND_NAMES
                .iter()
                .map(|(name, _)| as_word(name))
                .collect();
            format!(
                "there is no kind of layer named {word}; the kinds are {}",
                known.join(", ")
            )
        })
}
