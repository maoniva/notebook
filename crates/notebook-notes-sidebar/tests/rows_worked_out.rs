use geometry::{Point, Rect, Size};
use host_contract::{KeyConventions, PointerKind};
use interface_kit::Theme;
use notebook_model::{Id, NoteId, NoteOrder, NoteSummary, Time, TimeZone};
use notebook_notes_sidebar::{NoteList, NoteListBands, NoteListPlace, NoteListRows};
use text_layout::Fonts;

const NOON_22_NOVEMBER_2026: Time = Time::from_unix_millis(1_795_348_800_000);
const NOON_23_NOVEMBER_2026: Time = Time::from_unix_millis(1_795_435_200_000);

fn note(number: u8, preview: &str) -> NoteSummary {
    NoteSummary {
        id: NoteId::new(Id::from_bytes([number; 16])),
        created: NOON_22_NOVEMBER_2026,
        modified: NOON_22_NOVEMBER_2026,
        written: None,
        block_count: 1,
        text_bytes: 10,
        large_heading_count: 0,
        small_heading_count: 0,
        height: None,
        preview: Some(preview.to_owned()),
    }
}

fn three_notes() -> Vec<NoteSummary> {
    vec![note(1, "Milk"), note(2, "Bread"), note(3, "Eggs")]
}

struct PlacedNoteList {
    note_list: NoteList,
    fonts: Fonts,
}

impl PlacedNoteList {
    fn with_three_notes() -> Self {
        let pointer = PointerKind::Mouse;
        let mut placed = Self {
            note_list: NoteList::new(
                Theme::LIGHT.for_pointer(pointer),
                KeyConventions::ControlKey,
                pointer,
            ),
            fonts: Fonts::bundled(),
        };
        placed.place_at_width(250.0);
        placed.give(&three_notes(), NoteOrder::Created, NOON_22_NOVEMBER_2026);
        placed
    }

    fn place_at_width(&mut self, width: f32) {
        let content = Rect::new(Point::new(0.0, 0.0), Size::new(width, 600.0));
        self.note_list.place(
            NoteListPlace {
                content,
                shown: content,
                bands: NoteListBands::Beside { below: 70.0 },
            },
            3,
        );
    }

    fn give(&mut self, notes: &[NoteSummary], note_order: NoteOrder, now: Time) -> u64 {
        self.give_in_zone(notes, note_order, now, &TimeZone::UTC)
    }

    fn give_in_zone(
        &mut self,
        notes: &[NoteSummary],
        note_order: NoteOrder,
        now: Time,
        time_zone: &TimeZone,
    ) -> u64 {
        let before = self.note_list.rows_worked_out();
        self.note_list.give_rows(
            (NoteListRows::Notes(notes), note_order),
            now,
            time_zone,
            &mut self.fonts,
        );
        self.note_list.rows_worked_out() - before
    }

    fn words(&self) -> Vec<(&str, &str)> {
        self.note_list
            .rows()
            .iter()
            .map(|row| {
                (
                    row.row.first_line.as_str(),
                    row.row.second_line.as_deref().unwrap_or_default(),
                )
            })
            .collect()
    }
}

#[test]
fn the_same_notes_given_again_work_out_no_row_as_only_the_count_shows() {
    let mut placed = PlacedNoteList::with_three_notes();
    let revision = placed.note_list.rows_revision();

    let worked_out = placed.give(&three_notes(), NoteOrder::Created, NOON_22_NOVEMBER_2026);

    assert_eq!(
        (worked_out, placed.note_list.rows_revision()),
        (0, revision)
    );
}

#[test]
fn a_note_typed_in_works_out_its_own_row_alone() {
    let mut placed = PlacedNoteList::with_three_notes();
    let revision = placed.note_list.rows_revision();
    let mut notes = three_notes();
    notes[1].preview = Some("Breadcrumbs".to_owned());

    let worked_out = placed.give(&notes, NoteOrder::Created, NOON_22_NOVEMBER_2026);

    assert_eq!(worked_out, 1);
    assert_ne!(placed.note_list.rows_revision(), revision);
    assert_eq!(
        placed.words(),
        [
            ("Milk", "12:00 PM"),
            ("Breadcrumbs", "12:00 PM"),
            ("Eggs", "12:00 PM")
        ]
    );
}

#[test]
fn a_note_whose_row_reads_the_same_leaves_the_rows_revision_as_it_was() {
    let mut placed = PlacedNoteList::with_three_notes();
    let revision = placed.note_list.rows_revision();
    let mut notes = three_notes();
    notes[1].text_bytes = 11;

    let worked_out = placed.give(&notes, NoteOrder::Created, NOON_22_NOVEMBER_2026);

    assert_eq!(
        (worked_out, placed.note_list.rows_revision()),
        (1, revision)
    );
}

#[test]
fn every_row_is_worked_out_again_when_the_day_the_order_or_the_width_changes() {
    let mut placed = PlacedNoteList::with_three_notes();

    let next_day = placed.give(&three_notes(), NoteOrder::Created, NOON_23_NOVEMBER_2026);
    let words_the_next_day = placed.words()[0].1.to_owned();
    let other_order = placed.give(&three_notes(), NoteOrder::Modified, NOON_23_NOVEMBER_2026);
    placed.place_at_width(300.0);
    let wider = placed.give(&three_notes(), NoteOrder::Modified, NOON_23_NOVEMBER_2026);

    assert_eq!((next_day, other_order, wider), (3, 3, 3));
    assert_eq!(words_the_next_day, "Nov 22");
}

#[test]
fn notes_in_another_order_give_rows_in_that_order() {
    let mut placed = PlacedNoteList::with_three_notes();
    let notes = vec![note(3, "Eggs"), note(1, "Milk"), note(2, "Bread")];

    placed.give(&notes, NoteOrder::Created, NOON_22_NOVEMBER_2026);

    assert_eq!(
        placed
            .words()
            .iter()
            .map(|words| words.0)
            .collect::<Vec<_>>(),
        ["Eggs", "Milk", "Bread"]
    );
}

#[test]
fn a_note_changed_after_the_notes_moved_works_out_its_own_row_alone() {
    let mut placed = PlacedNoteList::with_three_notes();
    let mut notes = vec![note(3, "Eggs"), note(1, "Milk")];
    placed.give(&notes, NoteOrder::Created, NOON_22_NOVEMBER_2026);
    notes[0].preview = Some("Eggplant".to_owned());

    let worked_out = placed.give(&notes, NoteOrder::Created, NOON_22_NOVEMBER_2026);

    assert_eq!(worked_out, 1);
    assert_eq!(
        placed.words(),
        [("Eggplant", "12:00 PM"), ("Milk", "12:00 PM")]
    );
}

#[test]
fn every_row_is_worked_out_again_in_a_new_time_zone() {
    let mut placed = PlacedNoteList::with_three_notes();
    let nine_hours_east = TimeZone::new(9 * 3_600, Vec::new());

    let worked_out = placed.give_in_zone(
        &three_notes(),
        NoteOrder::Created,
        NOON_22_NOVEMBER_2026,
        &nine_hours_east,
    );

    assert_eq!(worked_out, 3);
    assert_eq!(
        placed.words(),
        [
            ("Milk", "9:00 PM"),
            ("Bread", "9:00 PM"),
            ("Eggs", "9:00 PM")
        ]
    );
}
