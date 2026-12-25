use drawing::{Colour, DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Scale, Size, Vector, pixels_from_whole_u32};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    TextInputDocument,
};

const LAYER_KEY: u64 = 7;
const ROWS_SHOWN: u32 = 4;
const ROW_HEIGHT: f32 = 25.0;
const PAPER: Colour = Colour::opaque(255, 255, 255);

/// What changes in each frame of a [`LayersApp`], whose layer keeps its content number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowsChange {
    /// Every row takes another colour in its place: a wrong content number.
    Coloured,
    /// The rows scroll by one, so that the layer moves and covers the next of the same rows.
    Scrolled,
    /// Every row but the first takes another colour, and the layer says it covers the first alone.
    ColouredOutsideTheCovered,
}

/// An app that draws rows in one layer, named `rows`, that keeps its key and its content number in every frame.
#[derive(Debug)]
pub struct LayersApp {
    change: RowsChange,
    area: Size,
    scale: Scale,
    frames_drawn: u32,
}

impl LayersApp {
    /// An app whose rows change so in each frame.
    #[must_use]
    pub const fn new(change: RowsChange) -> Self {
        Self {
            change,
            area: Size::new(0.0, 0.0),
            scale: Scale(1.0),
            frames_drawn: 0,
        }
    }

    /// The name of the view that would declare the layer of `key`.
    #[must_use]
    pub fn name_of_layer(key: u64) -> Option<String> {
        (key == LAYER_KEY).then(|| "rows".to_owned())
    }

    fn rows(&self) -> Group {
        let first_row = match self.change {
            RowsChange::Scrolled => self.frames_drawn,
            RowsChange::Coloured | RowsChange::ColouredOutsideTheCovered => 0,
        };
        let rows_covered = match self.change {
            RowsChange::Coloured | RowsChange::Scrolled => ROWS_SHOWN,
            RowsChange::ColouredOutsideTheCovered => 1,
        };
        let mut items = DisplayList::new();
        for row in first_row..first_row + ROWS_SHOWN {
            items.push(DisplayItem::FillRect {
                rect: self.rect_of_rows(row, 1),
                colour: self.colour_of(row),
            });
        }
        let covered = self.rect_of_rows(first_row, rows_covered);
        Group::new(items)
            .moved(Vector::new(0.0, -covered.origin.y))
            .layered(Layer {
                key: LAYER_KEY,
                content_number: 1,
                covered,
            })
    }

    const fn colour_of(&self, row: u32) -> Colour {
        let another_colour = match self.change {
            RowsChange::Coloured => self.frames_drawn % 2 == 1,
            RowsChange::Scrolled => false,
            RowsChange::ColouredOutsideTheCovered => row > 0 && self.frames_drawn % 2 == 1,
        };
        match (another_colour, row.is_multiple_of(2)) {
            (true, _) => Colour::opaque(0, 0, 200),
            (false, true) => Colour::opaque(200, 0, 0),
            (false, false) => Colour::opaque(0, 200, 0),
        }
    }

    fn rect_of_rows(&self, first: u32, count: u32) -> Rect {
        Rect::new(
            Point::new(0.0, pixels_from_whole_u32(first) * ROW_HEIGHT),
            Size::new(self.area.width, pixels_from_whole_u32(count) * ROW_HEIGHT),
        )
    }
}

impl App for LayersApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = event.kind {
            self.area = state.area.size;
            self.scale = state.area.scale;
        }
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, _: FrameRequest) -> Frame {
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), self.area),
            colour: PAPER,
        });
        display_list.push(DisplayItem::Group(self.rows()));
        self.frames_drawn += 1;
        Frame {
            size: self.area,
            scale: self.scale,
            display_list,
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}
