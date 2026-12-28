use std::fmt::Write as _;

use host_macos::ScrollEventPhase;

/// What happened to a menu, whether the kit's or the platform's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuMoment {
    /// The input that asks for the menu was given: the click on its button, or the finger lifting from it.
    Asked,
    /// The first of the menu showed.
    Shown,
    /// The input that closes the menu with nothing chosen was given.
    Dismissed,
    /// Nothing of the menu showed any more.
    Gone,
}

/// One thing a scroll trace saw, at a time in milliseconds on the trace's clock, which is the system's clock for
/// events and refreshes alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollTraceEntry {
    /// The display refreshed, at the time the platform gives for that refresh, with the time between refreshes.
    Refresh {
        /// When the refresh happened.
        at_ms: f64,
        /// The time from one refresh to the next.
        interval_ms: f64,
    },
    /// A scroll event reached the scroll view, at the time the event was made.
    ScrollEvent {
        /// When the event was made.
        at_ms: f64,
        /// Where the event stands in a gesture on the trackpad.
        gesture: ScrollEventPhase,
        /// Where the event stands in the momentum after a gesture.
        momentum: ScrollEventPhase,
        /// How far the event scrolls, in points: positive shows what lies above.
        delta_y: f64,
    },
    /// The pointer dragged the scroll bar's knob, to a place along the scroll bar's track.
    KnobDragged {
        /// When the drag event was made.
        at_ms: f64,
        /// The pointer's place along the track, from 0 at its top to 1 at its bottom.
        track_fraction: f64,
    },
    /// The pointer dragged a selection to a place past the bottom of the scroll view.
    SelectionDragged {
        /// When the drag event was made.
        at_ms: f64,
        /// How far past the bottom of the scroll view the pointer is, in points, or above its top when negative.
        past_the_end: f64,
    },
    /// The scroll view moved.
    ScrollerMoved {
        /// When the move was seen.
        at_ms: f64,
        /// How far the scroll view is from its start, in points.
        scroller_offset: f64,
    },
    /// The length that scrolls changed, or was first seen.
    ScrollerExtent {
        /// When the change was seen.
        at_ms: f64,
        /// The full length that scrolls, in points.
        extent: f64,
        /// How much of it the scroll view shows at once, in points.
        visible_height: f64,
    },
    /// The app drew a frame.
    FrameDrawn {
        /// When the frame was finished.
        at_ms: f64,
        /// How long the app, the drawing and the presenting took.
        took_ms: f64,
    },
    /// The graphics card finished the commands of a frame the app drew.
    FrameFinished {
        /// When the graphics card finished them.
        at_ms: f64,
        /// How long the frame's drawing took, the main thread and the graphics card together: from the start of
        /// drawing it on the main thread to the graphics card finishing it.
        drawing_ms: f64,
    },
    /// Frames presented whose finishing the graphics card never reported: more were waiting than the host keeps, or
    /// the graphics card failed them.
    FramesLost {
        /// When the host gave them up.
        at_ms: f64,
        /// How many.
        count: u32,
    },
    /// A key that types was given to the window.
    KeyTyped {
        /// When the key was given.
        at_ms: f64,
    },
    /// A menu was asked for, showed, was dismissed or had gone.
    Menu {
        /// When it happened.
        at_ms: f64,
        /// Which of these it was.
        moment: MenuMoment,
    },
    /// What a frame the app drew showed, as the app reports it just before the frame is drawn and presented.
    FrameContents {
        /// When the app gave the frame.
        at_ms: f64,
        /// How many items of its content the frame drew in the viewport.
        drawn_items: u32,
        /// How far past an end of its content the frame drew its content, in points: below the end when positive,
        /// above the start when negative.
        bounce: i32,
        /// Whether the frame was the last one drawn, kept while the app reads far content.
        kept: bool,
    },
    /// What the window showed was handed to the screen, as the platform's commit at the end of a turn of the event
    /// loop.
    Committed {
        /// When the commit ended.
        at_ms: f64,
        /// How far the scroll view was from its start, in points.
        scroller_offset: f64,
        /// Where the scroll bar's knob was, from 0 at the top of its track to 1 at the bottom.
        knob_fraction: f64,
        /// How long the event loop worked before this commit, from the first time it handled its sources since the
        /// last commit: the handling of input, the layout pass, the app's frame and the commit together.
        took_ms: f64,
    },
}

impl ScrollTraceEntry {
    /// When the entry happened, in milliseconds.
    #[must_use]
    pub const fn at_ms(&self) -> f64 {
        match *self {
            Self::Refresh { at_ms, .. }
            | Self::ScrollEvent { at_ms, .. }
            | Self::KnobDragged { at_ms, .. }
            | Self::SelectionDragged { at_ms, .. }
            | Self::ScrollerMoved { at_ms, .. }
            | Self::ScrollerExtent { at_ms, .. }
            | Self::FrameDrawn { at_ms, .. }
            | Self::FrameFinished { at_ms, .. }
            | Self::FramesLost { at_ms, .. }
            | Self::KeyTyped { at_ms }
            | Self::Menu { at_ms, .. }
            | Self::FrameContents { at_ms, .. }
            | Self::Committed { at_ms, .. } => at_ms,
        }
    }

    /// Whether the entry is input that should change what the window shows: a scroll event that scrolls, a drag of
    /// the knob, or a key that types.
    #[must_use]
    pub fn is_input(&self) -> bool {
        match *self {
            Self::ScrollEvent { delta_y, .. } => delta_y != 0.0,
            Self::KnobDragged { .. } | Self::KeyTyped { .. } => true,
            _ => false,
        }
    }
}

/// What a scroll trace recorded, in the order it was recorded.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScrollTrace {
    /// The entries, in the order they were recorded.
    pub entries: Vec<ScrollTraceEntry>,
}

/// Why a line of a scroll trace could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadableTraceLine {
    /// The line's number, counted from 1.
    pub line: usize,
    /// The line's words.
    pub text: String,
}

impl std::fmt::Display for UnreadableTraceLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "line {} of the scroll trace cannot be read: {}",
            self.line, self.text
        )
    }
}

impl std::error::Error for UnreadableTraceLine {}

const PHASE_WORDS: [(ScrollEventPhase, &str); 7] = [
    (ScrollEventPhase::Absent, "absent"),
    (ScrollEventPhase::MayBegin, "may-begin"),
    (ScrollEventPhase::Began, "began"),
    (ScrollEventPhase::Changed, "changed"),
    (ScrollEventPhase::Stationary, "stationary"),
    (ScrollEventPhase::Ended, "ended"),
    (ScrollEventPhase::Cancelled, "cancelled"),
];

const MENU_WORDS: [(MenuMoment, &str); 4] = [
    (MenuMoment::Asked, "asked"),
    (MenuMoment::Shown, "shown"),
    (MenuMoment::Dismissed, "dismissed"),
    (MenuMoment::Gone, "gone"),
];

fn menu_word(moment: MenuMoment) -> &'static str {
    MENU_WORDS
        .iter()
        .find(|(known, _)| *known == moment)
        .map_or("asked", |(_, word)| word)
}

fn menu_of_words(words: &[&str]) -> Option<ScrollTraceEntry> {
    let [_, at_ms, moment] = *words else {
        return None;
    };
    Some(ScrollTraceEntry::Menu {
        at_ms: at_ms.parse().ok()?,
        moment: MENU_WORDS
            .iter()
            .find(|(_, known)| *known == moment)
            .map(|(moment, _)| *moment)?,
    })
}

fn phase_word(phase: ScrollEventPhase) -> &'static str {
    PHASE_WORDS
        .iter()
        .find(|(known, _)| *known == phase)
        .map_or("absent", |(_, word)| word)
}

fn phase_of_word(word: &str) -> Option<ScrollEventPhase> {
    PHASE_WORDS
        .iter()
        .find(|(_, known)| *known == word)
        .map(|(phase, _)| *phase)
}

impl ScrollTrace {
    /// The trace as text, one line an entry, which [`Self::from_text`] reads back.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for entry in &self.entries {
            let _ = writeln!(text, "{}", entry_line(entry));
        }
        text
    }

    /// Reads a trace that [`Self::to_text`] wrote. Empty lines are skipped.
    ///
    /// # Errors
    ///
    /// Returns the first line that is not an entry.
    pub fn from_text(text: &str) -> Result<Self, UnreadableTraceLine> {
        let mut entries = Vec::new();
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let entry = entry_of_line(line).ok_or_else(|| UnreadableTraceLine {
                line: index + 1,
                text: line.to_owned(),
            })?;
            entries.push(entry);
        }
        Ok(Self { entries })
    }
}

fn entry_line(entry: &ScrollTraceEntry) -> String {
    match *entry {
        ScrollTraceEntry::Refresh { at_ms, interval_ms } => {
            format!("refresh {at_ms:.3} every {interval_ms:.3}")
        }
        ScrollTraceEntry::ScrollEvent {
            at_ms,
            gesture,
            momentum,
            delta_y,
        } => format!(
            "scroll-event {at_ms:.3} gesture {} momentum {} delta {delta_y:.2}",
            phase_word(gesture),
            phase_word(momentum)
        ),
        ScrollTraceEntry::KnobDragged {
            at_ms,
            track_fraction,
        } => format!("knob-dragged {at_ms:.3} to {track_fraction:.4}"),
        ScrollTraceEntry::SelectionDragged {
            at_ms,
            past_the_end,
        } => format!("selection-dragged {at_ms:.3} past {past_the_end:.2}"),
        ScrollTraceEntry::ScrollerMoved {
            at_ms,
            scroller_offset,
        } => format!("scroller-moved {at_ms:.3} to {scroller_offset:.2}"),
        ScrollTraceEntry::ScrollerExtent {
            at_ms,
            extent,
            visible_height,
        } => format!("scroller-extent {at_ms:.3} extent {extent:.2} visible {visible_height:.2}"),
        ScrollTraceEntry::FrameDrawn { at_ms, took_ms } => {
            format!("frame-drawn {at_ms:.3} took {took_ms:.3}")
        }
        ScrollTraceEntry::FrameFinished { at_ms, drawing_ms } => {
            format!("frame-finished {at_ms:.3} drawing {drawing_ms:.3}")
        }
        ScrollTraceEntry::FramesLost { at_ms, count } => {
            format!("frames-lost {at_ms:.3} count {count}")
        }
        ScrollTraceEntry::KeyTyped { at_ms } => format!("key-typed {at_ms:.3}"),
        ScrollTraceEntry::Menu { at_ms, moment } => menu_line(at_ms, moment),
        ScrollTraceEntry::FrameContents {
            at_ms,
            drawn_items,
            bounce,
            kept,
        } => format!(
            "frame-contents {at_ms:.3} items {drawn_items} bounce {bounce} {}",
            if kept { "kept" } else { "new" }
        ),
        ScrollTraceEntry::Committed {
            at_ms,
            scroller_offset,
            knob_fraction,
            took_ms,
        } => format!(
            "committed {at_ms:.3} at {scroller_offset:.2} knob {knob_fraction:.4} took {took_ms:.3}"
        ),
    }
}

fn menu_line(at_ms: f64, moment: MenuMoment) -> String {
    format!("menu {at_ms:.3} {}", menu_word(moment))
}

fn entry_of_line(line: &str) -> Option<ScrollTraceEntry> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let kind = *words.first()?;
    if kind == "scroll-event" {
        return scroll_event_of_words(&words);
    }
    if kind == "frame-contents" {
        return frame_contents_of_words(&words);
    }
    if kind == "menu" {
        return menu_of_words(&words);
    }
    if kind == "frames-lost" {
        return frames_lost_of_words(&words);
    }
    let values = labelled_numbers(&words, labels_of(kind)?)?;
    let at_ms = values[0];
    Some(match (kind, values.as_slice()) {
        ("refresh", &[_, interval_ms]) => ScrollTraceEntry::Refresh { at_ms, interval_ms },
        ("knob-dragged", &[_, track_fraction]) => ScrollTraceEntry::KnobDragged {
            at_ms,
            track_fraction,
        },
        ("selection-dragged", &[_, past_the_end]) => ScrollTraceEntry::SelectionDragged {
            at_ms,
            past_the_end,
        },
        ("scroller-moved", &[_, scroller_offset]) => ScrollTraceEntry::ScrollerMoved {
            at_ms,
            scroller_offset,
        },
        ("scroller-extent", &[_, extent, visible_height]) => ScrollTraceEntry::ScrollerExtent {
            at_ms,
            extent,
            visible_height,
        },
        ("frame-drawn", &[_, took_ms]) => ScrollTraceEntry::FrameDrawn { at_ms, took_ms },
        ("frame-finished", &[_, drawing_ms]) => {
            ScrollTraceEntry::FrameFinished { at_ms, drawing_ms }
        }
        ("key-typed", &[_]) => ScrollTraceEntry::KeyTyped { at_ms },
        ("committed", &[_, scroller_offset, knob_fraction, took_ms]) => {
            ScrollTraceEntry::Committed {
                at_ms,
                scroller_offset,
                knob_fraction,
                took_ms,
            }
        }
        _ => return None,
    })
}

fn frames_lost_of_words(words: &[&str]) -> Option<ScrollTraceEntry> {
    let [_, at_ms, "count", count] = *words else {
        return None;
    };
    Some(ScrollTraceEntry::FramesLost {
        at_ms: at_ms.parse().ok()?,
        count: count.parse().ok()?,
    })
}

const fn labels_of(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind.as_bytes() {
        b"refresh" => &["every"],
        b"selection-dragged" => &["past"],
        b"knob-dragged" | b"scroller-moved" => &["to"],
        b"scroller-extent" => &["extent", "visible"],
        b"frame-drawn" => &["took"],
        b"frame-finished" => &["drawing"],
        b"key-typed" => &[],
        b"committed" => &["at", "knob", "took"],
        _ => return None,
    })
}

fn labelled_numbers(words: &[&str], labels: &[&str]) -> Option<Vec<f64>> {
    if words.len() != 2 + 2 * labels.len() {
        return None;
    }
    let mut values = vec![words[1].parse::<f64>().ok()?];
    for (index, label) in labels.iter().enumerate() {
        if words[2 + 2 * index] != *label {
            return None;
        }
        values.push(words[3 + 2 * index].parse::<f64>().ok()?);
    }
    Some(values)
}

fn scroll_event_of_words(words: &[&str]) -> Option<ScrollTraceEntry> {
    match *words {
        [
            _,
            at_ms,
            "gesture",
            gesture,
            "momentum",
            momentum,
            "delta",
            delta_y,
        ] => Some(ScrollTraceEntry::ScrollEvent {
            at_ms: at_ms.parse().ok()?,
            gesture: phase_of_word(gesture)?,
            momentum: phase_of_word(momentum)?,
            delta_y: delta_y.parse().ok()?,
        }),
        _ => None,
    }
}

fn frame_contents_of_words(words: &[&str]) -> Option<ScrollTraceEntry> {
    match *words {
        [_, at_ms, "items", drawn_items, "bounce", bounce, shown] => {
            Some(ScrollTraceEntry::FrameContents {
                at_ms: at_ms.parse().ok()?,
                drawn_items: drawn_items.parse().ok()?,
                bounce: bounce.parse().ok()?,
                kept: match shown {
                    "kept" => true,
                    "new" => false,
                    _ => return None,
                },
            })
        }
        _ => None,
    }
}
