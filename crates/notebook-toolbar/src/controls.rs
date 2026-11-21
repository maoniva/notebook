use interface_kit::Picture;
use notebook_editor::NamedAction;
use notebook_model::Kind;
use text_layout::TextStyle;

use crate::pictures;

/// One control of the toolbar: its name, what it shows and which group it sits in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarControl {
    /// Its name: the name of its action in the action table, or `list` or `more` for the toolbar's own controls.
    pub name: &'static str,
    /// What it shows.
    pub face: ControlFace,
    /// The group of controls it belongs to, set apart from the next group by a divider.
    pub group: ControlGroup,
}

/// What a toolbar control shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControlFace {
    /// Letters in a style, on a square control.
    Letters(&'static str, TextStyle),
    /// A word, on a control as wide as the word.
    Word(&'static str),
    /// A drawn picture, on a square control.
    Picture(Picture),
    /// Letters on one segment of the segmented control the group makes.
    Segment(&'static str),
}

/// A group of the toolbar's controls, set apart from the next group by a divider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlGroup {
    /// Cut, shown while the selection holds characters.
    Cut,
    /// Copy, shown while the selection holds characters.
    Copy,
    /// Paste, shown while the clipboard holds something to paste.
    Paste,
    /// Bold, italic, underline, strikethrough and highlight.
    Formats,
    /// The list control.
    List,
    /// Outdent and indent.
    Indents,
    /// Large heading, small heading and body, as one segmented control.
    Headings,
    /// Select all, shown while the selection holds characters and is not the whole note.
    SelectAll,
    /// Undo and redo.
    UndoAndRedo,
    /// The more control, which opens the menu.
    More,
}

const fn control(name: &'static str, face: ControlFace, group: ControlGroup) -> ToolbarControl {
    ToolbarControl { name, face, group }
}

const fn letters(name: &'static str, text: &'static str, style: TextStyle) -> ToolbarControl {
    control(
        name,
        ControlFace::Letters(text, style),
        ControlGroup::Formats,
    )
}

const fn picture(name: &'static str, picture: Picture, group: ControlGroup) -> ToolbarControl {
    control(name, ControlFace::Picture(picture), group)
}

const fn segment(name: &'static str, text: &'static str) -> ToolbarControl {
    control(name, ControlFace::Segment(text), ControlGroup::Headings)
}

const BOLD: ToolbarControl = letters("bold", "B", TextStyle::BOLD);
const ITALIC: ToolbarControl = letters("italic", "I", TextStyle::ITALIC);
const UNDERLINE: ToolbarControl = letters("underline", "U", TextStyle::UNDERLINE);
const STRIKETHROUGH: ToolbarControl = letters("strikethrough", "S", TextStyle::STRIKETHROUGH);
const HIGHLIGHT: ToolbarControl = letters("highlight", "A", TextStyle::HIGHLIGHT);
const LIST: ToolbarControl = picture("list", pictures::BULLET_LIST, ControlGroup::List);
const OUTDENT: ToolbarControl = picture("outdent", pictures::OUTDENT, ControlGroup::Indents);
const INDENT: ToolbarControl = picture("indent", pictures::INDENT, ControlGroup::Indents);
const LARGE_HEADING: ToolbarControl = segment("large heading", "T1");
const SMALL_HEADING: ToolbarControl = segment("small heading", "T2");
const BODY: ToolbarControl = segment("body", "Aa");
const MORE: ToolbarControl = picture("more", pictures::MORE, ControlGroup::More);

/// The toolbar's controls with a finger, from the leading end.
pub const FINGER_CONTROLS: &[ToolbarControl] = &[
    control("cut", ControlFace::Word("Cut"), ControlGroup::Cut),
    control("copy", ControlFace::Word("Copy"), ControlGroup::Copy),
    control("paste", ControlFace::Word("Paste"), ControlGroup::Paste),
    BOLD,
    ITALIC,
    UNDERLINE,
    STRIKETHROUGH,
    HIGHLIGHT,
    LIST,
    OUTDENT,
    INDENT,
    LARGE_HEADING,
    SMALL_HEADING,
    BODY,
    control(
        "select all",
        ControlFace::Word("Select All"),
        ControlGroup::SelectAll,
    ),
    picture("undo", pictures::UNDO, ControlGroup::UndoAndRedo),
    picture("redo", pictures::REDO, ControlGroup::UndoAndRedo),
    MORE,
];

/// The toolbar's controls with a mouse or a pen, from the leading end.
pub const MOUSE_CONTROLS: &[ToolbarControl] = &[
    LIST,
    OUTDENT,
    INDENT,
    BOLD,
    ITALIC,
    UNDERLINE,
    STRIKETHROUGH,
    HIGHLIGHT,
    LARGE_HEADING,
    SMALL_HEADING,
    BODY,
    MORE,
];

/// The name of the more menu's item that opens the platform's edit menu.
pub const OPEN_EDIT_MENU: &str = "open edit menu";

/// The names of the toolbar's controls that name no action from the action table: the list control, the more
/// control and the more menu's item.
pub const OWN_CONTROL_NAMES: &[&str] = &["list", "more", OPEN_EDIT_MENU];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextList {
    Bullet,
    Numbered,
    Checkbox,
    None,
}

impl NextList {
    pub fn after(kind: Option<Kind>) -> Self {
        match kind.map(Kind::unchecked) {
            Some(Kind::Bullet) => Self::Numbered,
            Some(Kind::Numbered) => Self::Checkbox,
            Some(Kind::Checkbox { .. }) => Self::None,
            _ => Self::Bullet,
        }
    }

    pub const fn picture(self) -> Picture {
        match self {
            Self::Bullet => pictures::BULLET_LIST,
            Self::Numbered => pictures::NUMBERED_LIST,
            Self::Checkbox => pictures::CHECKBOX_LIST,
            Self::None => pictures::NO_LIST,
        }
    }

    pub const fn action(self) -> NamedAction {
        match self {
            Self::Bullet => NamedAction::ToggleListKind(Kind::Bullet),
            Self::Numbered => NamedAction::ToggleListKind(Kind::Numbered),
            Self::Checkbox => NamedAction::ToggleListKind(Kind::Checkbox { checked: false }),
            Self::None => NamedAction::SetKind(Kind::Body),
        }
    }

    pub const fn described(self) -> &'static str {
        match self {
            Self::Bullet => "list next bullet",
            Self::Numbered => "list next numbered",
            Self::Checkbox => "list next checkbox",
            Self::None => "list next none",
        }
    }
}
