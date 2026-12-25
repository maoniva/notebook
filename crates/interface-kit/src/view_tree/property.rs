use reactive_values::{Derived, Mapped, Reactive, Readable};

use crate::animation::Animated;

/// What a view's property takes: a value, a handle, or a handle with a plain function of its value.
///
/// A read inside a view's drawing or measuring is tracked, so the view draws or measures again when a handle's value
/// changes.
pub trait Property<T>: 'static {
    /// Reads the property's value with `read`.
    fn read_with<R>(&self, read: impl FnOnce(&T) -> R) -> R;

    /// Reads with `read` the value the property comes to rest at, if it is an animated value.
    fn read_at_rest_with<R>(&self, read: impl FnOnce(&T) -> R) -> Option<R> {
        let _ = read;
        None
    }

    /// The animated value it reads, if it is one, which the view that reads it keeps, so that the kit asks for frames
    /// while it moves.
    fn animated_value(&self) -> Option<Animated> {
        None
    }
}

impl<T: PartialEq + 'static> Property<T> for Reactive<T> {
    fn read_with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        self.with(read)
    }
}

impl<T: PartialEq + 'static> Property<T> for Derived<T> {
    fn read_with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        self.with(read)
    }
}

impl<H: Readable<S> + 'static, S: 'static, T: 'static> Property<T> for Mapped<H, S, T> {
    fn read_with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        self.with(read)
    }
}

impl Property<String> for &'static str {
    fn read_with<R>(&self, read: impl FnOnce(&String) -> R) -> R {
        read(&(*self).to_owned())
    }
}

impl Property<Self> for String {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl<T: 'static> Property<Self> for Vec<T> {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for bool {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for geometry::Point {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for crate::Theme {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for crate::view_tree::TextLook {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for crate::FormWordsKind {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for crate::BarButtonContent {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for u8 {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for f32 {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}

impl Property<Self> for u32 {
    fn read_with<R>(&self, read: impl FnOnce(&Self) -> R) -> R {
        read(self)
    }
}
