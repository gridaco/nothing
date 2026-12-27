use std::{ops::Deref, sync::Arc};

/// Something big that everything showing it shares, so that a picture is
/// cheap to copy and to keep.
///
/// Two are equal when they are one and the same thing, which costs nothing to
/// see, or else when they hold the same.
#[derive(Debug)]
pub struct Shared<T>(Arc<T>);

impl<T> Shared<T> {
    pub fn new(content: T) -> Self {
        Self(Arc::new(content))
    }

    /// While it lives, its address tells it apart from any other, so a painter
    /// can keep what it made from it.
    pub fn arc(&self) -> &Arc<T> {
        &self.0
    }
}

impl<T: Default> Default for Shared<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> From<T> for Shared<T> {
    fn from(content: T) -> Self {
        Self::new(content)
    }
}

impl<T> From<Arc<T>> for Shared<T> {
    fn from(content: Arc<T>) -> Self {
        Self(content)
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

impl<T: Eq> Eq for Shared<T> {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn the_same_thing_is_equal_without_being_read() {
        struct Read<'a>(u8, &'a Cell<usize>);
        impl PartialEq for Read<'_> {
            fn eq(&self, other: &Self) -> bool {
                self.1.set(self.1.get() + 1);
                self.0 == other.0
            }
        }
        let reads = Cell::new(0);
        let one = Shared::new(Read(1, &reads));
        assert!(one == one.clone());
        assert_eq!(reads.get(), 0);
        assert!(one == Shared::new(Read(1, &reads)));
        assert!(one != Shared::new(Read(2, &reads)));
        assert_eq!(reads.get(), 2);
    }
}
