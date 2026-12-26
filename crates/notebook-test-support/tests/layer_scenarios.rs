use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::Instant;

use drawing::{DisplayList, FrameRenderer, FrameSize, KeptImageCounts};
use drawing_skia::{Image, ImageSize, LayerGroupDrawing, ProcessorRenderer};
use geometry::Scale;
use host_shared::FrameLog;
use interface_kit::{LayerKind, LayersOff};
use notebook_test_support::{
    LAYER_SCENARIO_STARTED, LAYER_SCENARIO_STOPPED, LayerScenario, LayerScenarioRenderer,
    LayerScenarioRun, Recipe, make_generated_library, run_layer_scenario,
};

use crate::support::new_test_folder;

const A_PIXEL_EACH: Scale = Scale(1.0);
const IPHONE_AT_A_PIXEL_EACH: ImageSize = ImageSize {
    width: 393,
    height: 852,
};

struct OnTheProcessor(ProcessorRenderer);

impl OnTheProcessor {
    fn drawing(layer_group_drawing: LayerGroupDrawing) -> Self {
        let mut renderer = ProcessorRenderer::new();
        renderer.set_layer_group_drawing(layer_group_drawing);
        Self(renderer)
    }
}

impl LayerScenarioRenderer for OnTheProcessor {
    fn draw(
        &mut self,
        stretches: &[DisplayList],
        scale: Scale,
        size: FrameSize,
    ) -> Result<(), String> {
        assert_eq!(scale, Scale(3.0));
        assert_eq!((size.width, size.height), (1179, 2556));
        let mut image = Image::blank(IPHONE_AT_A_PIXEL_EACH);
        self.0.start_frame_in_stretches(stretches.len());
        for stretch in stretches {
            self.0
                .draw_frame(stretch, A_PIXEL_EACH, &mut image)
                .map_err(|not_drawn| not_drawn.to_string())?;
        }
        Ok(())
    }

    fn kept_image_counts(&self) -> Option<KeptImageCounts> {
        Some(self.0.frame_layers().kept_image_counts())
    }
}

#[derive(Clone, Default)]
struct SharedLog(Rc<RefCell<Vec<u8>>>);

impl Write for SharedLog {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct MeasuredFrames {
    presented: usize,
    drew_again: Vec<usize>,
}

fn measured_frames(scenario: LayerScenario, layers_off: LayersOff) -> MeasuredFrames {
    let folder = new_test_folder();
    let library_file = folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &library_file).expect("the small library is made");
    let log = SharedLog::default();

    run_layer_scenario(
        &LayerScenarioRun {
            scenario,
            library_file,
            layers_off,
            rounds: 1,
        },
        &mut OnTheProcessor::drawing(LayerGroupDrawing::FromKeptImages),
        &mut FrameLog::writing_to(Instant::now(), Box::new(log.clone())),
    )
    .expect("the scenario runs");

    let log = String::from_utf8(log.0.take()).expect("the log is words");
    let measured: Vec<&str> = log
        .lines()
        .skip_while(|line| !line.starts_with(LAYER_SCENARIO_STARTED))
        .take_while(|line| !line.starts_with(LAYER_SCENARIO_STOPPED))
        .collect();
    MeasuredFrames {
        presented: measured
            .iter()
            .filter(|line| line.contains(" presented: "))
            .count(),
        drew_again: measured
            .iter()
            .filter_map(|line| line.split_once(" kept images: drawn_again="))
            .map(|(_, counts)| counts.split(' ').next().unwrap().parse().unwrap())
            .collect(),
    }
}

#[test]
fn a_shape_turning_over_a_still_screen_draws_no_kept_image_again_in_any_frame() {
    let frames = measured_frames(LayerScenario::Spinner, LayersOff::NONE);

    assert_eq!(frames.presented, 100);
    assert_eq!(frames.drew_again.len(), 100);
    assert_eq!(frames.drew_again.iter().max(), Some(&0));
}

#[test]
fn panning_the_strip_draws_images_again_in_few_frames_with_panes_as_layers_and_in_most_without() {
    let frames_drawing_again = |layers_off| {
        let frames = measured_frames(LayerScenario::StripPan, layers_off);
        assert!(frames.presented > 160, "{}", frames.presented);
        assert_eq!(frames.presented, frames.drew_again.len());
        let drawing_again = frames.drew_again.iter().filter(|drawn| **drawn > 0).count();
        (drawing_again, frames.presented)
    };

    let (with_panes, of_with) = frames_drawing_again(LayersOff::NONE);
    let (without_panes, of_without) = frames_drawing_again(LayersOff::of(&[LayerKind::Pane]));

    assert!(with_panes * 4 < of_with, "{with_panes} of {of_with}");
    assert!(
        without_panes * 4 > of_without * 3,
        "{without_panes} of {of_without}"
    );
}
