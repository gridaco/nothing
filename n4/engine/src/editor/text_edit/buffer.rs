use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TextAction {
    Insert {
        text: String,
    },
    Paste {
        text: String,
    },
    Cut {
        text: String,
    },
    Backspace,
    Delete,
    DeleteWordBackward,
    DeleteWordForward,
    Left {
        #[serde(default)]
        extend: bool,
    },
    Right {
        #[serde(default)]
        extend: bool,
    },
    WordLeft {
        #[serde(default)]
        extend: bool,
    },
    WordRight {
        #[serde(default)]
        extend: bool,
    },
    Start {
        #[serde(default)]
        extend: bool,
    },
    End {
        #[serde(default)]
        extend: bool,
    },
    Up {
        #[serde(default)]
        extend: bool,
    },
    Down {
        #[serde(default)]
        extend: bool,
    },
    LineStart {
        #[serde(default)]
        extend: bool,
    },
    LineEnd {
        #[serde(default)]
        extend: bool,
    },
    SelectAll,
    Undo,
    Redo,
    CompositionStart,
    CompositionUpdate {
        text: String,
    },
    CompositionCommit {
        text: String,
    },
    CompositionCancel,
}

#[cfg(test)]
mod study {
    use super::TextAction;
    use std::collections::VecDeque;
    use std::ops::Range;
    use std::time::{Duration, Instant};
    use unicode_segmentation::UnicodeSegmentation;

    const HISTORY_LIMIT: usize = 100;
    const HISTORY_GROUP_TIME: Duration = Duration::from_secs(2);

    #[derive(Clone, Debug)]
    struct State {
        text: String,
        anchor: usize,
        focus: usize,
    }

    impl State {
        fn range(&self) -> Range<usize> {
            self.anchor.min(self.focus)..self.anchor.max(self.focus)
        }
    }

    #[derive(Debug)]
    struct Composition {
        replacement: Range<usize>,
        text: String,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum EditGroup {
        Typing,
        Backspace,
        Delete,
    }

    #[derive(Debug)]
    pub(super) struct Buffer {
        state: State,
        stops: Vec<usize>,
        composition: Option<Composition>,
        undo: VecDeque<State>,
        redo: Vec<State>,
        group: Option<(EditGroup, Instant)>,
    }

    impl Buffer {
        pub(super) fn new(text: String) -> Self {
            let end = text.len();
            Self {
                stops: grapheme_stops(&text),
                state: State {
                    text,
                    anchor: end,
                    focus: end,
                },
                composition: None,
                undo: VecDeque::new(),
                redo: Vec::new(),
                group: None,
            }
        }

        pub(super) fn text(&self) -> &str {
            &self.state.text
        }

        pub(super) fn display(&self) -> String {
            let Some(composition) = self
                .composition
                .as_ref()
                .filter(|edit| !edit.text.is_empty())
            else {
                return self.state.text.clone();
            };
            let mut display = self.state.text.clone();
            display.replace_range(composition.replacement.clone(), &composition.text);
            display
        }

        pub(super) fn selection(&self) -> (usize, usize) {
            (self.state.anchor, self.state.focus)
        }

        pub(super) fn select(&mut self, anchor: usize, focus: usize) -> bool {
            if self.composing() {
                return false;
            }
            let previous = self.selection();
            self.state.anchor = self.floor_stop(anchor);
            self.state.focus = self.floor_stop(focus);
            self.group = None;
            self.selection() != previous
        }

        pub(super) fn composing(&self) -> bool {
            self.composition.is_some()
        }

        pub(super) fn preedit_range(&self) -> Option<Range<usize>> {
            self.composition
                .as_ref()
                .filter(|edit| !edit.text.is_empty())
                .map(|composition| {
                    let start = composition.replacement.start;
                    start..start + composition.text.len()
                })
        }

        pub(super) fn display_focus(&self) -> usize {
            self.preedit_range()
                .map_or(self.state.focus, |range| range.end)
        }

        pub(super) fn apply(&mut self, action: TextAction) -> bool {
            use TextAction::*;
            match action {
                CompositionStart => {
                    if self.composing() {
                        return false;
                    }
                    self.group = None;
                    self.composition = Some(Composition {
                        replacement: self.state.range(),
                        text: String::new(),
                    });
                    true
                }
                CompositionUpdate { text } => {
                    let Some(composition) = &mut self.composition else {
                        return false;
                    };
                    let text = normalize_newlines(text);
                    let changed = composition.text != text;
                    composition.text = text;
                    changed
                }
                CompositionCommit { text } => {
                    let Some(composition) = self.composition.take() else {
                        return false;
                    };
                    if !text.is_empty() {
                        self.replace(composition.replacement, normalize_newlines(text), None);
                    }
                    true
                }
                CompositionCancel => self.composition.take().is_some(),
                _ if self.composing() => false,
                Insert { text } => {
                    let group = (!text.contains(['\r', '\n'])).then_some(EditGroup::Typing);
                    self.insert(text, group)
                }
                Paste { text } => self.insert(text, None),
                Cut { text } => {
                    let selected = self.state.range();
                    !selected.is_empty()
                        && self.state.text[selected.clone()] == text
                        && self.replace(selected, String::new(), None)
                }
                Backspace => self.delete(false, false),
                Delete => self.delete(true, false),
                DeleteWordBackward => self.delete(false, true),
                DeleteWordForward => self.delete(true, true),
                Left { extend } => self.horizontal(false, extend, false),
                Right { extend } => self.horizontal(true, extend, false),
                WordLeft { extend } => self.horizontal(false, extend, true),
                WordRight { extend } => self.horizontal(true, extend, true),
                Start { extend } => self.move_to(0, extend),
                End { extend } => self.move_to(self.state.text.len(), extend),
                // The editor session resolves visual line movement against the shaped layout.
                Up { .. } | Down { .. } | LineStart { .. } | LineEnd { .. } => false,
                SelectAll => self.select(0, self.state.text.len()),
                Undo => {
                    let Some(previous) = self.undo.pop_back() else {
                        return false;
                    };
                    let current = self.restore(previous);
                    self.redo.push(current);
                    true
                }
                Redo => {
                    let Some(next) = self.redo.pop() else {
                        return false;
                    };
                    let current = self.restore(next);
                    self.undo.push_back(current);
                    true
                }
            }
        }

        fn insert(&mut self, text: String, group: Option<EditGroup>) -> bool {
            !text.is_empty() && self.replace(self.state.range(), normalize_newlines(text), group)
        }

        fn delete(&mut self, forward: bool, word: bool) -> bool {
            let mut range = self.state.range();
            if range.is_empty() {
                let next = self.adjacent(forward, word);
                range = self.state.focus.min(next)..self.state.focus.max(next);
            }
            let group = if forward {
                EditGroup::Delete
            } else {
                EditGroup::Backspace
            };
            self.replace(range, String::new(), (!word).then_some(group))
        }

        fn replace(&mut self, range: Range<usize>, text: String, group: Option<EditGroup>) -> bool {
            let end = range.start + text.len();
            if self.state.text[range.clone()] == text {
                return self.move_to(end, false);
            }

            let now = Instant::now();
            let group = group.filter(|_| self.state.anchor == self.state.focus);
            let merges = group.is_some_and(|kind| {
                self.group.is_some_and(|(previous, at)| {
                    previous == kind && now.duration_since(at) < HISTORY_GROUP_TIME
                })
            });
            if !merges {
                if self.undo.len() == HISTORY_LIMIT {
                    self.undo.pop_front();
                }
                self.undo.push_back(self.state.clone());
            }
            self.redo.clear();
            self.group = group.map(|kind| (kind, now));
            self.state.text.replace_range(range, &text);
            self.stops = grapheme_stops(&self.state.text);
            // Insertion or deletion can join two graphemes across the edited range.
            self.state.focus = self.stops[self.stops.partition_point(|&offset| offset < end)];
            self.state.anchor = self.state.focus;
            true
        }

        fn restore(&mut self, state: State) -> State {
            self.group = None;
            self.stops = grapheme_stops(&state.text);
            std::mem::replace(&mut self.state, state)
        }

        fn move_to(&mut self, focus: usize, extend: bool) -> bool {
            let anchor = if extend { self.state.anchor } else { focus };
            self.select(anchor, focus)
        }

        fn horizontal(&mut self, forward: bool, extend: bool, word: bool) -> bool {
            let range = self.state.range();
            let focus = if !extend && !range.is_empty() {
                if forward { range.end } else { range.start }
            } else {
                self.adjacent(forward, word)
            };
            self.move_to(focus, extend)
        }

        fn adjacent(&self, forward: bool, word: bool) -> usize {
            let focus = self.state.focus;
            if word {
                let words = self.state.text.unicode_word_indices();
                return if forward {
                    let end = words
                        .map(|(start, text)| start + text.len())
                        .find(|&end| end > focus)
                        .unwrap_or(self.state.text.len());
                    self.stops[self.stops.partition_point(|&offset| offset < end)]
                } else {
                    let start = words
                        .take_while(|&(start, _)| start < focus)
                        .last()
                        .map_or(0, |(start, _)| start);
                    self.floor_stop(start)
                };
            }
            if forward {
                let index = self.stops.partition_point(|&offset| offset <= focus);
                self.stops
                    .get(index)
                    .copied()
                    .unwrap_or(self.state.text.len())
            } else {
                let index = self.stops.partition_point(|&offset| offset < focus);
                self.stops[index.saturating_sub(1)]
            }
        }

        fn floor_stop(&self, offset: usize) -> usize {
            self.stops[self.stops.partition_point(|&stop| stop <= offset) - 1]
        }
    }

    fn grapheme_stops(text: &str) -> Vec<usize> {
        text.grapheme_indices(true)
            .map(|(offset, _)| offset)
            .chain(std::iter::once(text.len()))
            .collect()
    }

    fn normalize_newlines(text: String) -> String {
        if text.contains('\r') {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn composition_previews_a_replacement_without_mutating_the_draft() {
            let mut buffer = Buffer::new("前旧後".into());
            buffer.select(6, 3);
            assert!(buffer.apply(TextAction::CompositionStart));
            assert!(buffer.apply(TextAction::CompositionUpdate {
                text: "한".into()
            }));
            assert_eq!(buffer.text(), "前旧後");
            assert_eq!(buffer.display(), "前한後");
            assert_eq!(buffer.preedit_range(), Some(3..12));
            assert_eq!(buffer.display_focus(), 12);
            assert!(!buffer.apply(TextAction::Delete));
            assert!(buffer.apply(TextAction::CompositionCancel));
            assert_eq!(buffer.display(), "前旧後");
            assert_eq!(buffer.selection(), (6, 3));
            assert!(!buffer.apply(TextAction::Undo));
        }

        #[test]
        fn composition_commits_once_and_undo_restores_the_selection() {
            let mut buffer = Buffer::new("前旧後".into());
            buffer.select(3, 6);
            buffer.apply(TextAction::CompositionStart);
            buffer.apply(TextAction::CompositionUpdate {
                text: "かんこく".into(),
            });
            assert!(buffer.apply(TextAction::CompositionCommit {
                text: "韓国".into()
            }));
            assert!(!buffer.apply(TextAction::CompositionCommit {
                text: "韓国".into()
            }));
            assert_eq!(buffer.text(), "前韓国後");
            assert_eq!(buffer.selection(), (9, 9));
            assert!(buffer.apply(TextAction::Undo));
            assert_eq!(buffer.text(), "前旧後");
            assert_eq!(buffer.selection(), (3, 6));
            assert!(buffer.apply(TextAction::Redo));
            assert_eq!(buffer.text(), "前韓国後");
        }

        #[test]
        fn deleting_visits_whole_graphemes_across_scripts() {
            let mut buffer = Buffer::new("🇰🇷e\u{301}한".into());
            assert!(buffer.apply(TextAction::Backspace));
            assert_eq!(buffer.text(), "🇰🇷e\u{301}");
            assert!(buffer.apply(TextAction::Backspace));
            assert_eq!(buffer.text(), "🇰🇷");
            assert!(buffer.apply(TextAction::Backspace));
            assert_eq!(buffer.text(), "");
            assert!(buffer.apply(TextAction::Undo));
            assert_eq!(buffer.text(), "🇰🇷e\u{301}한");
        }

        #[test]
        fn insertion_can_join_the_grapheme_on_the_right() {
            let mut buffer = Buffer::new("\u{301}".into());
            buffer.select(0, 0);
            assert!(buffer.apply(TextAction::Insert { text: "e".into() }));
            assert_eq!(buffer.selection(), (3, 3));
            assert!(buffer.apply(TextAction::Backspace));
            assert_eq!(buffer.text(), "");
        }
    }
}
