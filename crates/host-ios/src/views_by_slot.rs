use host_contract::SlotKey;

/// The views a host lays at the platform view slots of one area, each found again by its slot's key.
///
/// A view whose slot is gone is kept, for the caller to hide, and is the slot's again when it comes back.
#[derive(Debug)]
pub struct ViewsBySlot<V> {
    shown: Vec<(SlotKey, V)>,
    gone: Vec<(SlotKey, V)>,
}

impl<V> Default for ViewsBySlot<V> {
    fn default() -> Self {
        Self {
            shown: Vec::new(),
            gone: Vec::new(),
        }
    }
}

impl<V> ViewsBySlot<V> {
    /// Gives each of `slots`, from back to front, its view, made with `make` for a slot that never had one.
    ///
    /// It calls `put_over` with each view that has to move and the one it goes right over, or `None` for the backmost.
    /// A view that is still in its place among the others is left alone, so that a finger on it keeps it.
    pub fn follow(
        &mut self,
        slots: &[SlotKey],
        mut make: impl FnMut(SlotKey) -> V,
        mut put_over: impl FnMut(&V, Option<&V>),
    ) {
        let mut before: Vec<Option<(SlotKey, V)>> = std::mem::take(&mut self.shown)
            .into_iter()
            .map(Some)
            .collect();
        let mut places_left_alone = 0;
        for &slot in slots {
            let place =
                (before.iter()).position(|kept| kept.as_ref().is_some_and(|(key, _)| *key == slot));
            let stays = place.is_some_and(|place| place >= places_left_alone);
            let view = place
                .and_then(|place| before[place].take())
                .or_else(|| self.take_gone(slot))
                .map_or_else(|| make(slot), |(_, view)| view);
            if stays {
                places_left_alone = place.map_or(places_left_alone, |place| place + 1);
            } else {
                put_over(&view, self.shown.last().map(|(_, under)| under));
            }
            self.shown.push((slot, view));
        }
        self.gone.extend(before.into_iter().flatten());
    }

    /// The views of the slots there are, from back to front.
    pub fn shown(&self) -> impl Iterator<Item = (SlotKey, &V)> {
        self.shown.iter().map(|(key, view)| (*key, view))
    }

    /// The views kept for slots that are gone.
    pub fn gone(&self) -> impl Iterator<Item = &V> {
        self.gone.iter().map(|(_, view)| view)
    }

    fn take_gone(&mut self, slot: SlotKey) -> Option<(SlotKey, V)> {
        let place = self.gone.iter().position(|(key, _)| *key == slot)?;
        Some(self.gone.swap_remove(place))
    }
}
