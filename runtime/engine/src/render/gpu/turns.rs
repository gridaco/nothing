//! Whose turn it is to work.
//!
//! In software a picture takes all processors, so two engines at once are no
//! faster than one after the other. And a driver can break: two devices of
//! Mesa's that work at the same time write over each other's memory, and that
//! ends the whole program. It is enough if one of them only looks for a card.
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// A waiting room. Whoever comes draws a number, and whoever came first is
/// next. With a plain lock, an export could take one turn after the other
/// while the editor waits.
pub(super) struct Turns {
    numbers: Mutex<Numbers>,
    called: Condvar,
}

struct Numbers {
    /// The one that the next to come gets.
    next: u64,
    /// The one whose turn it is.
    now: u64,
}

/// All others wait until this is gone.
pub(super) struct Turn<'t>(&'t Turns);

impl Turns {
    pub(super) const fn new() -> Self {
        Self {
            numbers: Mutex::new(Numbers { next: 0, now: 0 }),
            called: Condvar::new(),
        }
    }

    /// Wait until everybody who came earlier is done. Whoever has a turn
    /// already would wait for itself.
    pub(super) fn wait(&self) -> Turn<'_> {
        let mut numbers = self.numbers();
        let mine = numbers.next;
        numbers.next += 1;
        while numbers.now != mine {
            let called = self.called.wait(numbers);
            numbers = called.unwrap_or_else(PoisonError::into_inner);
        }
        Turn(self)
    }

    fn numbers(&self) -> MutexGuard<'_, Numbers> {
        self.numbers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.numbers().now += 1;
        self.0.called.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render_runtime::RenderBackend, render_snapshot::SourceSnapshot};
    use anyhow::{Result, ensure};
    use std::thread;

    #[test]
    fn everybody_gets_a_turn_in_the_order_they_came() {
        let turns = Turns::new();
        let served = Mutex::new(Vec::new());
        thread::scope(|scope| {
            let first = turns.wait();
            for guest in 1..=5 {
                let (turns, served) = (&turns, &served);
                scope.spawn(move || {
                    let _turn = turns.wait();
                    served.lock().unwrap().push(guest);
                });
                while turns.numbers().next <= guest {
                    thread::yield_now();
                }
            }
            assert!(served.lock().unwrap().is_empty());
            drop(first);
        });
        assert_eq!(served.into_inner().unwrap(), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn whoever_fails_gives_the_turn_back() {
        let turns = Turns::new();
        thread::scope(|scope| {
            let fails = scope.spawn(|| {
                let _turn = turns.wait();
                panic!("a frame that is broken off");
            });
            assert!(fails.join().is_err());
        });
        turns.wait();
    }

    /// Every edit opens another engine, and playback, exports and thumbnails
    /// have engines of their own.
    #[test]
    fn two_engines_can_work_at_the_same_time() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let scene = |name, content: String| {
            let path = folder.path().join(name);
            let xml = format!(r#"<scene width="60" height="60">{content}</scene>"#);
            std::fs::write(&path, xml)?;
            SourceSnapshot::open(&path, &Default::default())
        };
        let dot = |number: usize| {
            let (x, y) = (number % 20 * 3, number / 20 * 3);
            format!(
                r##"<shape>
                    <rect anchor-u="0" anchor-v="0" offset-x="{x}" offset-y="{y}" width="3" height="3"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>"##
            )
        };
        let mut heavy: String = (0..400).map(dot).collect();
        for _ in 0..8 {
            heavy = format!(r#"<group><filter><blur sigma="1"/></filter>{heavy}</group>"#);
        }
        let scenes = [
            scene("heavy.nothing", heavy)?,
            scene("small.nothing", dot(0))?,
        ];
        let paint = |scene: &SourceSnapshot| -> Result<_> {
            Ok(scene.prepare(RenderBackend::Auto)?.render(0)?.rgba)
        };
        let ten_times = |scene| -> Result<()> {
            let first = paint(scene)?;
            ensure!(first.contains(&255), "nothing was painted");
            for _ in 1..10 {
                ensure!(paint(scene)? == first, "it looks different");
            }
            Ok(())
        };
        thread::scope(|scope| {
            let both = (scenes.each_ref()).map(|scene| scope.spawn(move || ten_times(scene)));
            both.into_iter().try_for_each(|one| one.join().unwrap())
        })
    }
}
