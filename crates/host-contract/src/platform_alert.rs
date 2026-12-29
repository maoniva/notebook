/// An alert the app hands the host for the platform to show
/// ([`ServiceRequest::ShowAlert`](crate::ServiceRequest::ShowAlert)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformAlert {
    /// What it asks.
    pub title: String,
    /// Words under the title.
    pub message: Option<String>,
    /// A field for one line of text, which takes the keyboard's focus as the alert opens.
    pub field: Option<AlertField>,
    /// Its buttons, in the order the app's own dialog lays them from the leading side; the platform places them.
    pub buttons: Vec<AlertButton>,
}

/// The text field of an alert the platform shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertField {
    /// The text it opens with, all of it selected.
    pub text: String,
    /// What it shows while it holds no text.
    pub placeholder: String,
    /// What a person would call it.
    pub label: String,
    /// What the app says of `text`.
    pub check: AlertFieldCheck,
}

/// What the app says of the text in an alert's field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertFieldCheck {
    /// Whether the app would accept it. The [`Default`](AlertButtonKind::Default) button is disabled while it would not.
    pub accepted: bool,
    /// What is wrong with it, for the alert to show.
    pub problem: Option<String>,
}

/// One button of an alert the platform shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertButton {
    /// Its word.
    pub label: String,
    /// What pressing it does, which says how the platform shows it and which keys press it.
    pub kind: AlertButtonKind,
}

/// What pressing a button of an alert does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlertButtonKind {
    /// It gives up: Escape presses it.
    Cancel,
    /// It does what the alert asks: Return presses it.
    Default,
    /// It does what the alert asks, which deletes or loses something: no key alone presses it.
    Destructive,
}

/// How an alert the platform showed closed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct AlertAnswer {
    /// The place of the button pressed among [`PlatformAlert::buttons`], from 0, or `None` when it closed with none
    /// pressed.
    pub button: Option<usize>,
    /// All the text its field held then, for an alert that has one.
    pub text: Option<String>,
}
