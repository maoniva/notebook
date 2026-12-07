use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};

use drawing::DisplayList;
use drawing_skia::{RendererPreparation, TextureLike};
use geometry::Scale;

/// A renderer of its own on a thread of its own, which draws each view it is given off the screen, so that Metal
/// compiles the programs the view needs there and keeps them in its cache, where the main thread's renderer then
/// finds them.
///
/// It counts each view it has drawn, or failed to draw, and calls its wake after each. The thread and its renderer
/// end once it is dropped and has drawn what it was given.
pub struct WarmUpThread {
    views: Sender<(DisplayList, Scale, TextureLike)>,
    views_readied: Arc<AtomicUsize>,
    views_given: usize,
}

impl WarmUpThread {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let (views, views_to_ready) = channel::<(DisplayList, Scale, TextureLike)>();
        let views_readied = Arc::new(AtomicUsize::new(0));
        let readied_on_the_thread = Arc::clone(&views_readied);
        std::thread::spawn(move || {
            let mut renderer = RendererPreparation::start().finish().ok();
            for (display_list, scale, like) in views_to_ready {
                if let Some(renderer) = renderer.as_mut() {
                    let _not_drawn_is_drawn_again_on_the_main_thread =
                        renderer.warm_up_like(&display_list, scale, like);
                }
                readied_on_the_thread.fetch_add(1, Ordering::Release);
                wake();
            }
        });
        Self {
            views,
            views_readied,
            views_given: 0,
        }
    }

    /// Gives the thread a view to ready, and its place among those given.
    pub fn ready(&mut self, display_list: DisplayList, scale: Scale, like: TextureLike) -> usize {
        let place = self.views_given;
        self.views_given += 1;
        if self.views.send((display_list, scale, like)).is_err() {
            self.views_readied.fetch_add(1, Ordering::Release);
        }
        place
    }

    /// Whether the view given at `place` is readied.
    pub fn has_readied(&self, place: usize) -> bool {
        self.views_readied.load(Ordering::Acquire) > place
    }
}
