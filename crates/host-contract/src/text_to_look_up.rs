use geometry::Point;

/// A text the app asks the platform to show what it knows of
/// ([`HostRequest::LookUp`](crate::HostRequest::LookUp)), and how the app draws it, for a platform that draws the text
/// again beside its panel.
#[derive(Clone, Debug, PartialEq)]
pub struct TextToLookUp {
    /// The text, with no white space around it.
    pub text: String,
    /// Where the text starts on its first line's baseline, in the app area, or where the pointer was pressed when that
    /// lies outside the area or is not laid out.
    pub baseline_start: Point,
    /// The size it is drawn at, in pixels.
    pub text_size: u16,
}
