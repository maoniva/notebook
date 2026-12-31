/// Which page of controls the test app shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsPage {
    /// A list labelled "Rows" of [`crate::LIST_PAGE_ROWS`] rows down the app area's left side,
    /// [`crate::LIST_PAGE_WIDTH`] wide, with the keyboard's focus. Row `n`, from 1, reads "Row n" over "Second line
    /// n". A press or Return on a row marks it and reveals it, and a finger's swipe to the right past its threshold
    /// writes "Swipe pressed" into its second line.
    List,
    /// A menu button labelled "Fruit" at the app area's top left, [`crate::MENU_BUTTON`], whose menu, labelled "Fruit"
    /// too, has items with a check mark, a second line, sections, a disabled item, a submenu "Berries" and a
    /// destructive item. A press on the button, or Down, Return or Space, opens it; a second menu button, "Low Fruit",
    /// as large and as far left, [`crate::LOW_MENU_BUTTON_ABOVE_BOTTOM`] above the bottom of the app area, opens the
    /// same items in a menu labelled "Low Fruit"; a third, "Our Fruit", as large, at [`crate::OUR_MENU_BUTTON`], opens
    /// them in a menu labelled "Our Fruit", which is the kit's on an iPhone whose platform shows menus too; a secondary
    /// press anywhere else opens them at the pointer. A line of text says "Nothing Chosen", or "Chose" and the item
    /// chosen last.
    Menu,
    /// A rounded text field labelled "Name" at [`crate::FIELD_ORIGIN`], [`crate::FIELD_WIDTH`] wide, with the
    /// placeholder "Untitled" and the keyboard's focus, whose text input document is the app's. A line of text says
    /// "Nothing Submitted", "Submitted" and the text when Return was last pressed, or "Cancelled" after Escape. It
    /// cuts, copies and pastes plain text through the host's clipboard.
    Field,
    /// A line of text "Fruit: Apples" and four buttons: "Rename…" at [`crate::RENAME_BUTTON`], which asks for a new
    /// name in a dialog "Rename Fruit" with a text field labelled "Name", and "Throw Away…" at
    /// [`crate::THROW_AWAY_BUTTON`], which asks "Throw Away Apples?" with a destructive button. An empty name, or
    /// "Pears" in any case, is refused with a problem, shown once the name was changed or Return pressed. Two more,
    /// "Our Rename…" at [`crate::OUR_RENAME_BUTTON`] and "Our Throw Away…" at [`crate::OUR_THROW_AWAY_BUTTON`], ask the
    /// same in dialogs that are the kit's on an iPhone whose platform shows alerts too.
    Dialog,
    /// A button labelled "Choose Day" at the app area's top left, [`crate::CALENDAR_BUTTON`], whose press, Return or
    /// Space opens a calendar's panel labelled "Day" below it, with 10 November 2026 chosen and 22 November 2026 as
    /// today, its words in English and its weeks from Sunday, or the platform's day picker on an iPhone whose platform
    /// has one. Another, "Our Choose Day" at [`crate::OUR_CALENDAR_BUTTON`], opens the calendar there too. A line
    /// beside the first says "Day" and the day set last.
    Calendar,
    /// The kit's views: two buttons, "First" and "Second", 100 by 28 at 20 20 and 128 20,
    /// named `first button` and `second button` and described as buttons, which Tab moves the keyboard's focus
    /// between, and below them the words "Nothing Pressed", or "Pressed" and the
    /// button pressed last, named `pressed words`.
    Views,
    /// The kit's views, with a layer that moves: a button labelled "Move", 100 by 28 at 20 20, named `move button`,
    /// and a pane 160 by 80 at 20 60, named `pane`, which declares a layer and holds the words "Pane", named
    /// `pane words`. Each press of the button moves the pane right by [`crate::PANE_MOVE`] through its group's
    /// offset alone.
    Layer,
    /// The kit's animation: buttons 64 by 28 at 20 20, 92 20, 164 20, 236 20 and 308 20, labelled "Ease", "Spring",
    /// "Coast", "Level" and "Grow" and named `ease button`, `spring button`, `coast button`, `level button` and `grow
    /// button`. The first three move a box 60 by 40 at 20 70, named `box`, inside a view named `box animation`, to its
    /// other end, [`crate::BOX_TRAVEL`] right or back, by an eased move of [`crate::EASED_MOVE_MILLIS`] slow at both
    /// ends, the theme's spring or the theme's coast. A drag moves the box across, and its release springs it to
    /// whichever end is nearer where a coast from there would rest. A coasting box 60 by 40 at 20 130, named `coasting
    /// box` inside `coasting box animation`, moves across with a drag and coasts on when let go. A meter 200 by 12 at
    /// 20 190, named `meter`, fills from its left by its level, from a quarter to three quarters and back over 200 ms
    /// at each press of "Level". A panel 200 wide at 20 220, named `panel`, holds the words "Panel" and, after a press
    /// of "Grow", "Grown" below them; a box 60 by 20 below it, named `glider`, glides on the theme's spring to where
    /// the panel's growing puts it.
    Animation,
    /// A store in a scope: a button 100 by 28 at 20 20, named `form button`, labelled "Close Form" while the form
    /// shows and "Open Form" while it does not, and below it the form, named `form`, which shows at the start. The form
    /// holds a rounded text field labelled "Name", named `name field`, 240 wide, whose text is the form's draft; the
    /// words `draft words`, "No Draft" or "Draft" and the draft; a stepper of its own action type, with buttons "Back"
    /// and "Next", 60 by 28, named `back button` and `next button`, around the words `step words`, "Step 1 of 3" to
    /// "Step 3 of 3"; and a button "Done", 100 by 28, named `done button`. The draft and the step are the form's store,
    /// made in its scope, so closing the form drops them. Done, or Return in the field, sends one action up to the
    /// page, which the words `done words` below the form show, "Nothing Done" or "Done", the name and the step; Escape
    /// in the field empties the draft.
    Store,
    /// The kit's bar of controls: a bar at [`crate::BAR_PAGE_BAR`], named `bar`, holding the buttons "Bold" and
    /// "Italic", showing "B" and "I", a divider, the worded button "Clear", a segmented control of "Large Heading",
    /// "Small Heading" and "Body", showing "T1", "T2" and "Aa", "Undo", showing "U", and "Add", showing a plus, or the
    /// word "Added" while "Undo" is enabled, named
    /// `bold button`, `italic button`, `large heading segment` and so on, each sending its press when let go over it;
    /// "Bold" is shown on after an odd number of its presses, "Undo" is disabled until an odd number of presses of
    /// "Add", and a segment, "Large Heading" at the start, is chosen by its press. Below the bar the words "Nothing
    /// Pressed", or "Pressed" and the button pressed last, named `pressed words`, and at 20 104 a button "Fade", 100 by
    /// 28, named `fade button`, which fades the bar after an odd number of its presses. Beside it at
    /// 128 104 "Show Paste" puts a divider and the worded button "Paste" before the second bar's "Select All", or takes
    /// them away, and at 236 104 "Dark" shows both bars in the dark theme, or the light. At
    /// [`crate::BAR_PAGE_NARROW_BAR`] a second bar, [`crate::BAR_PAGE_NARROW_BAR_WIDTH`] wide, scrolls its buttons
    /// "Underline", "Strikethrough", "Select All" and "Cut", named
    /// `underline button` and so on, sideways, in the scroller `narrow bar` on a host with
    /// scrollers.
    Bar,
    /// The kit's form (`interface_kit::form`, not the store page's view named `form`), across the app area: a group
    /// "Profile" holding a row "Name" with a rounded text field labelled "Name", [`crate::FORM_FIELD_WIDTH`] wide, and
    /// a row "More" with a button "Show Nickname", which shows a row "Nickname" below it with a text field labelled
    /// "Nickname" and reads "Hide Nickname" while it shows, and hides it again; and a group "Layout" holding a row
    /// "Wide" with a button "Wide", [`crate::FORM_WIDE_VIEW_WIDTH`] by 28, which goes below its label in a narrow
    /// room, and a button "Across", 28 tall, across the whole width.
    Form,
    /// A button labelled "Open Overlay" at [`crate::OPEN_OVERLAY_BUTTON`], named `open overlay button`, whose press
    /// opens an overlay of several views: a panel at [`crate::OVERLAY_PANEL`] holding the buttons "First" and "Second",
    /// 80 by 28, named `first button` and `second button`, each filled with the held fill while pressed, a scroll view
    /// named `overlay lines` 100 tall holding [`crate::OVERLAY_LINES`] lines "Line 1" and on, each
    /// [`crate::OVERLAY_LINE_HEIGHT`] tall, a button "Close", named `close button`, which shuts the overlay, and a
    /// handle, named `overlay handle`, which a drag moves across. Lines of words below the Open Overlay button say
    /// "Pressed" and the overlay's button pressed last, or "Nothing", "Over" and the overlay's button the mouse is
    /// over, or "Nothing", and "Scrolled" and how far the scroll view has scrolled. A button labelled "Open With Field"
    /// at [`crate::OPEN_WITH_FIELD_BUTTON`], named `open with field button`, opens the same panel with a rounded text
    /// field labelled "Word", named `overlay field`, beside its Close button, and under the handle a view named
    /// `overlay paste place`, which the platform's paste control lies over on a host that lays one, and a line says
    /// "Typed" and the field's text, or how the field was last finished. A button labelled "Open With Menu" at
    /// [`crate::OPEN_WITH_MENU_BUTTON`], named `open with menu button`, opens the same panel with that field and, in
    /// place of the handle, at [`crate::OVERLAY_MENU_BUTTON`] and [`crate::OVERLAY_RENAME_BUTTON`], the menu page's
    /// menu button "Fruit", named `overlay menu button`, and the dialog page's button "Rename…", named `overlay rename
    /// button`; two lines say what the menu page's and the dialog page's lines do. A text field of the page's own,
    /// labelled "Page Word" and named `page field`, lies at [`crate::PAGE_FIELD`]. Under where the overlay's panel
    /// lies, at the same place and 260 tall, is a list labelled "Rows" of the list page's rows.
    Overlay,
    /// A button labelled "Open Panel" at [`crate::OPEN_PANEL_BUTTON`], named `open panel button`, whose press opens the
    /// kit's panel, titled "Panel" and named `panel`, whose body, [`crate::PANEL_BODY_HEIGHT`] tall, holds a button
    /// "First", 80 by 28, named `first button`, a rounded text field "Word", 160 wide, named `panel field`, fourteen
    /// texts "Line 1" and on, each 20 tall, and a button "Last", 80 by 28, named `last button`. Beside the button that
    /// opens it, words say "Pressed" and the panel's button pressed last, or "Nothing". From
    /// [`crate::PANEL_PAGE_LIST_TOP`] down, a list labelled "Rows" of the list page's rows spans the app area.
    Panel,
    /// The contest between gestures (`docs/design/gestures.md`). The page, named `page`, declares a drag to the left and
    /// the right. On it lie a view named `card` at [`crate::GESTURE_CARD`], which declares a tap, a double tap, a hold
    /// and a drag to the right, under a view named `fade` that only draws; a view named `pull` at
    /// [`crate::GESTURE_PULL`], which declares a drag down that goes first, only while the scroll view inside it, named
    /// `lines`, is at its top; beside that in the tree, and over the scroll view, a view named `badge` at
    /// [`crate::GESTURE_BADGE`], which declares a tap; a view named `tile` at [`crate::GESTURE_TILE`], which declares a
    /// tap, and in it a button labelled "Older", named `older button`, at [`crate::GESTURE_OLDER_BUTTON`], whose press
    /// goes by the kit's older routing; and a button labelled "Cover", named `cover button`, at
    /// [`crate::GESTURE_COVER_BUTTON`], whose press covers the card and the lines with an overlay of views, whose
    /// panel, named `cover`, declares a tap. A line says which gesture won last, as "Won by card tap", or "Won by
    /// Nothing".
    Gestures,
    /// A button labelled "Open Sheet" at [`crate::OPEN_SHEET_BUTTON`], named `open sheet button`, whose press opens a
    /// sheet of the platform's, on a host that shows them, [`crate::SHEET_HEIGHT`] tall. The sheet holds a button
    /// "First" at [`crate::SHEET_FIRST_BUTTON`], named `first button`, a button "Close" at
    /// [`crate::SHEET_CLOSE_BUTTON`], named `close button`, which closes it, a slider "Amount" at
    /// [`crate::SHEET_SLIDER_ORIGIN`], [`crate::SHEET_SLIDER_WIDTH`] wide, from 0 to 100 and at 60 at first, and a
    /// rounded text field "Word" at [`crate::SHEET_FIELD_ORIGIN`], [`crate::SHEET_FIELD_WIDTH`] wide, named `sheet
    /// field`, beside it a view 80 by 36, named `sheet paste place`, which the platform's paste control lies over on a
    /// host that lays one, and over that one's trailing 24 points a view named `sheet place over paste`, whose press
    /// counts as one of "First", and scrolls them, [`crate::SHEET_CONTENT_HEIGHT`] tall, down to the words "The End",
    /// named `sheet end words`. Words beside the button that opens it say how many times "First" was pressed and the
    /// slider's amount, as "First 0, Amount 60". A text field of the page's own, labelled "Page Word", as wide and
    /// named `sheet page field`, lies at [`crate::SHEET_PAGE_FIELD_ORIGIN`]. From [`crate::SHEET_PAGE_LIST_TOP`] down,
    /// a list labelled "Rows" of the list page's rows spans the app area.
    Sheet,
}

impl ControlsPage {
    /// The page a script names, such as `list`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "list" => Some(Self::List),
            "menu" => Some(Self::Menu),
            "field" => Some(Self::Field),
            "dialog" => Some(Self::Dialog),
            "calendar" => Some(Self::Calendar),
            "views" => Some(Self::Views),
            "layer" => Some(Self::Layer),
            "animation" => Some(Self::Animation),
            "store" => Some(Self::Store),
            "bar" => Some(Self::Bar),
            "form" => Some(Self::Form),
            "overlay" => Some(Self::Overlay),
            "panel" => Some(Self::Panel),
            "sheet" => Some(Self::Sheet),
            "gestures" => Some(Self::Gestures),
            _ => None,
        }
    }
}
