use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use drawing::DisplayList;
use drawing_skia::{GraphicsCardRenderer, RendererPreparation, TextureLike};
use geometry::Scale;

/// A renderer of its own on a thread of its own, which draws each view it is given off the screen, so that Metal
/// compiles the programs the view needs there and keeps them in its cache, where the main thread's renderer then
/// finds them.
///
/// It notes for each view whether it drew it, and calls its wake after each. A view it could not draw, because no
/// renderer could be made, the drawing failed or panicked, or the thread is gone, is noted as not drawn there, so the
/// warm-up goes on and draws it on the main thread alone. The thread and its renderer end once it is dropped and has
/// drawn what it was given.
pub struct WarmUpThread {
    views: Sender<ViewToReady>,
    drawn_there: Arc<Mutex<Vec<bool>>>,
    wake: Arc<dyn Fn() + Send + Sync>,
    views_given: usize,
}

struct ViewToReady {
    display_list: DisplayList,
    scale: Scale,
    like: TextureLike,
}

impl WarmUpThread {
    pub fn start(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (views, views_to_ready) = channel::<ViewToReady>();
        let drawn_there = Arc::new(Mutex::new(Vec::new()));
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let noted_on_the_thread = Arc::clone(&drawn_there);
        let wake_on_the_thread = Arc::clone(&wake);
        std::thread::spawn(move || {
            let mut renderer = catch_unwind(|| RendererPreparation::start().finish().ok())
                .ok()
                .flatten();
            for view in views_to_ready {
                let drawn = draw_catching_a_panic(&mut renderer, &view);
                note(&noted_on_the_thread, drawn);
                wake_on_the_thread();
            }
        });
        Self {
            views,
            drawn_there,
            wake,
            views_given: 0,
        }
    }

    /// Gives the thread a view to ready, and its place among those given.
    pub fn ready(&mut self, display_list: DisplayList, scale: Scale, like: TextureLike) -> usize {
        let place = self.views_given;
        self.views_given += 1;
        let view = ViewToReady {
            display_list,
            scale,
            like,
        };
        if self.views.send(view).is_err() {
            note(&self.drawn_there, false);
            (self.wake)();
        }
        place
    }

    /// Whether the thread drew the view given at `place`, or `None` while it is still readying it.
    pub fn drawn_there(&self, place: usize) -> Option<bool> {
        self.drawn_there
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(place)
            .copied()
    }
}

fn draw_catching_a_panic(renderer: &mut Option<GraphicsCardRenderer>, view: &ViewToReady) -> bool {
    let Some(ready) = renderer.as_mut() else {
        return false;
    };
    let drawn = catch_unwind(AssertUnwindSafe(|| {
        ready
            .warm_up_like(&view.display_list, view.scale, view.like)
            .is_ok()
    }));
    drawn.unwrap_or_else(|_panicked| {
        *renderer = None;
        false
    })
}

fn note(drawn_there: &Mutex<Vec<bool>>, drawn: bool) {
    drawn_there
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(drawn);
}
