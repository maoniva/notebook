use std::sync::mpsc::{Receiver, Sender, channel};

use drawing::DisplayList;
use drawing_skia::{Image, ProcessorRenderer};
use geometry::{Scale, Size};

use super::draw;

#[derive(Debug)]
pub(super) struct StraightThrough {
    to_draw: Sender<ListsToDraw>,
}

#[derive(Debug)]
struct ListsToDraw {
    lists: Vec<DisplayList>,
    size: Size,
    scale: Scale,
    drawn: Sender<Vec<Image>>,
}

pub(super) struct DrawingsStarted {
    drawn: Receiver<Vec<Image>>,
}

impl Default for StraightThrough {
    fn default() -> Self {
        let (to_draw, asked) = channel::<ListsToDraw>();
        std::thread::spawn(move || {
            let mut renderer = ProcessorRenderer::new();
            for asked in asked {
                let images = (asked.lists.iter())
                    .map(|list| draw(&mut renderer, list, asked.size, asked.scale))
                    .collect();
                drop(asked.drawn.send(images));
            }
        });
        Self { to_draw }
    }
}

impl StraightThrough {
    pub(super) fn start(
        &self,
        lists: Vec<DisplayList>,
        size: Size,
        scale: Scale,
    ) -> DrawingsStarted {
        let (drawn, images) = channel();
        drop(self.to_draw.send(ListsToDraw {
            lists,
            size,
            scale,
            drawn,
        }));
        DrawingsStarted { drawn: images }
    }
}

impl DrawingsStarted {
    pub(super) fn images(self) -> Vec<Image> {
        self.drawn
            .recv()
            .expect("the thread that draws straight through draws every list it is given")
    }
}
