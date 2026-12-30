use drawing::FrameSize;

/// Which of the surfaces kept from the frames before, of the sizes `kept`, each surface of the sizes `wanted` is drawn
/// on, or `None` for one that is made new.
///
/// One of the same size asks for no memory, so those are given out first. Then a surface takes any that is left, which
/// changes its size, so that there are never more than the most a frame wanted.
///
/// It is public for its tests alone, which run on Linux too, where the tests of the layer drawing cannot.
#[must_use]
pub fn kept_surfaces_to_draw_on(kept: &[FrameSize], wanted: &[FrameSize]) -> Vec<Option<usize>> {
    let mut left: Vec<usize> = (0..kept.len()).collect();
    let mut taken: Vec<Option<usize>> = (wanted.iter())
        .map(|size| {
            let place = left.iter().position(|index| kept[*index] == *size)?;
            Some(left.remove(place))
        })
        .collect();
    let mut left = left.into_iter();
    for surface in taken.iter_mut().filter(|surface| surface.is_none()) {
        *surface = left.next();
    }
    taken
}
