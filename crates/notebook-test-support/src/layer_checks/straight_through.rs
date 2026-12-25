use std::cell::OnceCell;
use std::sync::mpsc::{Receiver, Sender, channel};

use drawing::DisplayList;
use drawing_skia::{Image, ProcessorRenderer};
use geometry::{Scale, Size};

#[derive(Debug, Default)]
pub(super) struct StraightThrough {
    to_draw: OnceCell<Sender<ListsToDraw>>,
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

fn start_drawing_thread() -> Sender<ListsToDraw> {
    let (to_draw, asked) = channel::<ListsToDraw>();
    std::thread::spawn(move || {
        let mut renderer = ProcessorRenderer::new();
        for asked in asked {
            let images = (asked.lists.iter())
                .map(|list| renderer.draw_new_image(list, asked.size, asked.scale))
                .collect();
            drop(asked.drawn.send(images));
        }
    });
    to_draw
}

impl StraightThrough {
    pub(super) fn start(
        &self,
        lists: Vec<DisplayList>,
        size: Size,
        scale: Scale,
    ) -> DrawingsStarted {
        let (drawn, images) = channel();
        let to_draw = self.to_draw.get_or_init(start_drawing_thread);
        drop(to_draw.send(ListsToDraw {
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
