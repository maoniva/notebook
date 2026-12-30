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

impl PlatformAlert {
    /// Whether `button`, one of its own, cannot be pressed: a [`Default`](AlertButtonKind::Default) button while the
    /// app refuses the text in the field.
    #[must_use]
    pub fn disables(&self, button: &AlertButton) -> bool {
        button.kind == AlertButtonKind::Default
            && (self.field.as_ref()).is_some_and(|field| field.check != AlertFieldCheck::Accepted)
    }

    /// The words under its title: what is wrong with the text in the field, in place of its message, or its message.
    #[must_use]
    pub fn words_under_title(&self) -> Option<&str> {
        (self.field.as_ref())
            .and_then(|field| field.check.problem())
            .or(self.message.as_deref())
    }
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
pub enum AlertFieldCheck {
    /// The app would accept it.
    Accepted,
    /// The app would not accept it, and the [`Default`](AlertButtonKind::Default) button is disabled.
    Refused {
        /// What is wrong with it, for the alert to show, or `None` as an alert opens with a text nobody typed yet.
        problem: Option<String>,
    },
}

impl AlertFieldCheck {
    /// What the alert shows as wrong with the text, or `None`.
    #[must_use]
    pub fn problem(&self) -> Option<&str> {
        match self {
            Self::Accepted => None,
            Self::Refused { problem } => problem.as_deref(),
        }
    }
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
