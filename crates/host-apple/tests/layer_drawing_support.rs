use drawing::FrameSize;
use drawing_skia::{Image, RendererPreparation};
use host_apple::LayerDrawing;
use host_contract::Frame;

/// A drawing onto a layer of its own, on the Mac's graphics card.
pub fn layer_drawing() -> LayerDrawing {
    LayerDrawing::new(
        RendererPreparation::start()
            .finish()
            .expect("the Mac's graphics card draws"),
    )
}

/// The pixels of `frame` drawn at `size` on a layer.
pub fn read_back(frame: &Frame, size: FrameSize) -> Image {
    let mut drawing = layer_drawing();
    drawing.keep_frames_readable();
    drawing.draw(frame, size).expect("the frame is presented");
    drawing.last_frame().expect("the frame is read back")
}
