use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize, Group, Layer};
use drawing_skia::{CommandWatcher, GraphicsCardRenderer, RendererPreparation};
use geometry::{Point, Rect, Scale, Size};
use host_apple::{AfterFailedFrames, LayerDrawing};
use host_contract::Frame;
use objc2::Message;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSRange;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLCommandBuffer, MTLCommandBufferStatus, MTLCommandEncoder,
    MTLCommandQueue, MTLDevice, MTLResourceOptions,
};

use crate::layer_drawing_support::lines_without_times;

const PAPER: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 50.0));
const SIZE: FrameSize = FrameSize {
    width: 200,
    height: 100,
};
const BYTES_OF_PAPER: usize = 200 * 100 * 4;
const LONGEST_WAIT: Duration = Duration::from_secs(5);

fn paper() -> Frame {
    let mut items = DisplayList::new();
    items.push(DisplayItem::FillRect {
        rect: PAPER,
        colour: Colour::opaque(250, 249, 244),
    });
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::Group(Group::new(items).layered(Layer {
        key: 1,
        content_number: 1,
        covered: PAPER,
    })));
    Frame {
        size: PAPER.size,
        scale: Scale(2.0),
        display_list,
    }
}

fn renderer() -> GraphicsCardRenderer {
    RendererPreparation::start()
        .finish()
        .expect("the Mac's graphics card draws")
}

struct FailingCommands {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
}

impl FailingCommands {
    fn on_the_queue_of(renderer: &GraphicsCardRenderer) -> Self {
        Self {
            device: renderer.device().retain(),
            queue: renderer.command_queue().retain(),
        }
    }

    fn run(&self) {
        let commands = autoreleasepool(|_| {
            let freed_before_it_is_filled = self
                .device
                .newBufferWithLength_options(1 << 20, MTLResourceOptions::StorageModePrivate)
                .expect("the device makes a buffer");
            let commands = self
                .queue
                .commandBufferWithUnretainedReferences()
                .expect("the queue makes a command buffer");
            let encoder = commands.blitCommandEncoder().expect("it takes commands");
            encoder.fillBuffer_range_value(&freed_before_it_is_filled, NSRange::new(0, 1 << 20), 1);
            encoder.endEncoding();
            commands
        });
        commands.commit();
        commands.waitUntilCompleted();
        assert_eq!(commands.status(), MTLCommandBufferStatus::Error);
    }
}

fn drawing_with_failing_commands() -> (LayerDrawing, FailingCommands) {
    let renderer = renderer();
    let failing = FailingCommands::on_the_queue_of(&renderer);
    (LayerDrawing::new(renderer), failing)
}

#[test]
fn commands_that_fail_after_a_frame_was_drawn_let_go_of_every_kept_image_and_draw_each_layer_afresh()
 {
    let (mut drawing, failing) = drawing_with_failing_commands();
    let (woken, wakes) = mpsc::channel();
    drawing.wake_after_failed_frames(move || {
        let _ = woken.send(());
    });
    drawing
        .draw(&paper(), SIZE)
        .expect("the frame is presented");
    drawing
        .draw(&paper(), SIZE)
        .expect("the frame is presented");
    let before = drawing.kept_image_counts();

    failing.run();

    wakes
        .recv_timeout(LONGEST_WAIT)
        .expect("the host is woken though nothing asks for a frame");
    let mut after = None;
    let lines = lines_without_times(|frame_log| {
        after = drawing.let_go_after_failed_frames(Some(frame_log));
    });
    assert_eq!((before.drawn_again, before.only_composed), (0, 1));
    assert_eq!(after, Some(AfterFailedFrames::DrawAgain));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], "frame failed: after=DrawAgain");
    assert!(
        lines[1].starts_with("kept images let go: which=All bytes_kept_before=80000 bytes_kept=0 "),
        "{lines:?}"
    );
    drawing
        .draw(&paper(), SIZE)
        .expect("the frame is presented");
    let drawn_afresh = drawing.kept_image_counts();
    assert_eq!(
        (drawn_afresh.drawn_again, drawn_afresh.only_composed),
        (1, 0)
    );
    assert_eq!(drawn_afresh.bytes_kept, BYTES_OF_PAPER);
}

#[test]
fn frames_whose_commands_complete_keep_every_image() {
    let (mut drawing, _) = drawing_with_failing_commands();
    drawing
        .draw(&paper(), SIZE)
        .expect("the frame is presented");
    let _ = drawing.wait_for_the_graphics_card();

    assert_eq!(drawing.let_go_after_failed_frames(None), None);
    assert_eq!(drawing.kept_image_counts().bytes_kept, BYTES_OF_PAPER);
}

#[derive(Default)]
struct CommandCounts {
    made: AtomicU64,
    ended: AtomicU64,
}

impl CommandWatcher for CommandCounts {
    fn commands_made(&self) -> u64 {
        self.made.fetch_add(1, Ordering::SeqCst)
    }

    fn commands_ended(&self, _number: Option<u64>, failed: bool) {
        assert!(!failed);
        self.ended.fetch_add(1, Ordering::SeqCst);
    }
}

impl CommandCounts {
    fn ended_once_there_are(&self, count: u64) -> u64 {
        let deadline = Instant::now() + LONGEST_WAIT;
        while self.ended.load(Ordering::SeqCst) < count && Instant::now() < deadline {
            std::thread::yield_now();
        }
        self.ended.load(Ordering::SeqCst)
    }
}

#[test]
fn the_command_buffer_skia_draws_each_frame_with_is_watched_the_one_it_made_beforehand_too() {
    let mut renderer = renderer();
    let counts = Arc::new(CommandCounts::default());
    renderer.watch_commands(Arc::<CommandCounts>::clone(&counts));
    let mut texture = renderer
        .off_screen_texture(SIZE)
        .expect("the device makes a texture");
    let mut draw = || {
        renderer
            .draw_frame(&paper().display_list, Scale(2.0), &mut texture)
            .expect("Skia draws onto the texture");
    };

    draw();
    assert_eq!(counts.made.load(Ordering::SeqCst), 0);
    assert_eq!(counts.ended_once_there_are(1), 1);

    draw();
    assert_eq!(counts.made.load(Ordering::SeqCst), 1);
    assert_eq!(counts.ended_once_there_are(2), 2);
}
