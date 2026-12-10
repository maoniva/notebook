use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HostEvent, HostEventKind, HostRequest, HostTime,
    PointerEvent, WindowGrowth,
};
use interface_kit::{
    DrawContext, KitApp, KitParts, Length, OpenSidebars, SidePanelsEdgePointer, SidePanelsPlace,
    SidePanelsRoom, SidePanelsSizes, SidePanelsStart, SidebarPlaces, SidebarWidthRange,
    SidebarWidths, Style, Theme, View, column, side_panels, side_panels_place,
};

use crate::view_tree::{at as event_at, frame_at, never_kept, state};

const SIZES: SidePanelsSizes = SidePanelsSizes {
    left: SidebarWidthRange {
        least: 230.0,
        most: 400.0,
    },
    right: SidebarWidthRange {
        least: 230.0,
        most: 500.0,
    },
    middle_widest: 688.0,
    middle_least: 440.0,
    least_height: 360.0,
};

pub const NONE_OPEN: OpenSidebars = OpenSidebars {
    left: false,
    right: false,
};

pub const LEFT_OPEN: OpenSidebars = OpenSidebars {
    left: true,
    right: false,
};

pub const RIGHT_OPEN: OpenSidebars = OpenSidebars {
    left: false,
    right: true,
};

pub const BOTH_OPEN: OpenSidebars = OpenSidebars {
    left: true,
    right: true,
};

pub const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

type EdgeNews = Rc<RefCell<Vec<SidePanelsEdgePointer>>>;

#[derive(Debug)]
struct PanelsModel {
    started: (OpenSidebars, SidePanelsRoom),
    place: Rc<RefCell<Option<SidePanelsPlace>>>,
    edge_news: EdgeNews,
}

#[derive(Debug)]
pub struct PanelsUnderTest {
    app: KitApp<PanelsModel, SidePanelsPlace, SidePanelsEdgePointer>,
    pub place: SidePanelsPlace,
    edge_news: EdgeNews,
    window_requests: RefCell<Vec<HostRequest>>,
}

fn make_values(model: &PanelsModel) -> SidePanelsPlace {
    let place = side_panels_place(SIZES);
    let (open, room) = model.started;
    let start = SidePanelsStart {
        open,
        widths: SidebarWidths {
            left: 250.0,
            right: 230.0,
        },
        room,
        theme: Theme::LIGHT,
    };
    place.start(&start, at(0));
    *model.place.borrow_mut() = Some(place);
    place
}

const fn stamp_values(_: &PanelsModel, _: &SidePanelsPlace) {}

pub const LEFT_CONTENT: Colour = Colour::opaque(255, 0, 0);
pub const MIDDLE_CONTENT: Colour = Colour::opaque(0, 255, 0);
pub const RIGHT_CONTENT: Colour = Colour::opaque(0, 0, 255);

type ContentDraw = fn(&DrawContext, &mut DisplayList);

fn content(draw: ContentDraw) -> View<SidePanelsEdgePointer> {
    column(()).named("content").draw(draw).style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    })
}

fn fill(colour: Colour, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour,
    });
}

fn root(place: &SidePanelsPlace) -> View<SidePanelsEdgePointer> {
    side_panels(
        *place,
        content(|context, list| fill(LEFT_CONTENT, context, list)),
        content(|context, list| fill(MIDDLE_CONTENT, context, list)),
        content(|context, list| fill(RIGHT_CONTENT, context, list)),
        std::convert::identity,
    )
}

fn apply(model: PanelsModel, edge: SidePanelsEdgePointer) -> PanelsModel {
    model.edge_news.borrow_mut().push(edge);
    model
}

const fn other_events(_: &PanelsModel, _: &HostEvent) -> Option<SidePanelsEdgePointer> {
    None
}

pub fn panels_in(open: OpenSidebars, room: SidePanelsRoom) -> PanelsUnderTest {
    let place = Rc::new(RefCell::new(None));
    let edge_news = EdgeNews::default();
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: PanelsModel {
            started: (open, room),
            place: Rc::clone(&place),
            edge_news: Rc::clone(&edge_news),
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(event_at(
        0,
        HostEventKind::Started(state(Size::new(1600.0, 800.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    let place = place.borrow().expect("the place is made at set-up");
    PanelsUnderTest {
        app,
        place,
        edge_news,
        window_requests: RefCell::default(),
    }
}

pub fn closed_in(width: f32, window_growth: WindowGrowth) -> PanelsUnderTest {
    panels_in(NONE_OPEN, room(width, window_growth))
}

pub const fn room(width: f32, window_growth: WindowGrowth) -> SidePanelsRoom {
    SidePanelsRoom {
        area: Size::new(width, 800.0),
        window_growth,
        reduce_motion: false,
        window_buttons: None,
        scale: geometry::Scale(1.0),
    }
}

impl PanelsUnderTest {
    pub fn pointer(&mut self, pointer: PointerEvent, millis: u64) -> PointerHeard {
        let event = event_at(millis, HostEventKind::Pointer(pointer));
        let outcome = self.app.handle_event(event);
        self.app.draw_frame(frame_at(millis));
        PointerHeard {
            outcome,
            edges: self.edge_news.take(),
        }
    }

    pub fn places(&self) -> SidebarPlaces {
        self.place.places()
    }

    pub fn advance(&mut self, time: HostTime) -> Frame {
        self.place.advance(time);
        self.app.draw_frame(FrameRequest { time })
    }

    pub fn window_requests(&self) -> Vec<HostRequest> {
        self.drain_frame_requests();
        self.window_requests.take()
    }

    pub fn asks_for_frames_to_keep_moving(&self) -> bool {
        let _asked_for_before = self.drain_frame_requests();
        let asked_for_now = self.drain_frame_requests();
        asked_for_now > 0
    }

    fn drain_frame_requests(&self) -> usize {
        let mut requests = Vec::new();
        self.place.drain_requests(&mut requests);
        let (frames, of_the_window): (Vec<_>, Vec<_>) = requests
            .into_iter()
            .partition(|request| *request == HostRequest::Frame);
        self.window_requests.borrow_mut().extend(of_the_window);
        frames.len()
    }
}

#[derive(Debug)]
pub struct PointerHeard {
    pub outcome: EventOutcome,
    pub edges: Vec<SidePanelsEdgePointer>,
}

impl PointerHeard {
    pub fn over_edge(&self) -> Vec<bool> {
        self.edges.iter().map(|edge| edge.over_edge).collect()
    }
}
