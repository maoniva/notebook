/// Reading a value of any kind, through a handle, as a source of the derived value running now, if any.
pub trait Readable<T> {
    /// Reads the value with `read`.
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R;

    /// A copy of the value.
    #[track_caller]
    fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }
}

/// A handle with a plain function applied at each read. It is not kept: each read works it out again from its source.
#[derive(Debug)]
pub struct Mapped<H, S, T> {
    source: H,
    map: fn(&S) -> T,
}

impl<H: Clone, S, T> Clone for Mapped<H, S, T> {
    fn clone(&self) -> Self {
        Self {
            source: self.source.clone(),
            map: self.map,
        }
    }
}

impl<H: Copy, S, T> Copy for Mapped<H, S, T> {}

impl<H: Readable<S>, S, T> Readable<T> for Mapped<H, S, T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        let mapped = self.source.with(|source| (self.map)(source));
        read(&mapped)
    }
}

impl<H, S, T> Mapped<H, S, T> {
    pub(crate) const fn new(source: H, map: fn(&S) -> T) -> Self {
        Self { source, map }
    }
}
