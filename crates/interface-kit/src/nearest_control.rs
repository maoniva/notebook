use geometry::Rect;

/// Which of the controls side by side at `rects`, from the leading end, is nearest to `x`, splitting each gap halfway,
/// or `None` when `rects` is empty.
pub fn nearest_control(rects: &[Rect], x: f32) -> Option<usize> {
    let last = rects.len().checked_sub(1)?;
    Some(
        rects
            .windows(2)
            .position(|pair| {
                let between =
                    f32::midpoint(pair[0].origin.x + pair[0].size.width, pair[1].origin.x);
                x < between
            })
            .unwrap_or(last),
    )
}
