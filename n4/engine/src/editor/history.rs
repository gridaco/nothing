//! Ordering and branching for committed editor actions.

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Undo,
    Redo,
}

impl Direction {
    fn reversed(self) -> Self {
        match self {
            Self::Undo => Self::Redo,
            Self::Redo => Self::Undo,
        }
    }
}

pub(super) struct SelectionChange<S> {
    pub before: S,
    pub after: S,
}

impl<S> SelectionChange<S> {
    pub fn reversed(self) -> Self {
        Self {
            before: self.after,
            after: self.before,
        }
    }
}

pub(super) enum Step<D, S> {
    Document(D, SelectionChange<S>),
    Selection(SelectionChange<S>),
}

pub(super) struct History<D, S> {
    undo: Vec<Step<D, S>>,
    redo: Vec<Step<D, S>>,
}

impl<D, S> Default for History<D, S> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl<D, S> History<D, S> {
    pub fn record_document(&mut self, document: D, selection: SelectionChange<S>) {
        self.undo.push(Step::Document(document, selection));
        self.redo.clear();
    }

    pub fn record_selection(&mut self, selection: SelectionChange<S>) {
        self.undo.push(Step::Selection(selection));
        self.redo.retain(|step| matches!(step, Step::Document(..)));
    }

    pub fn peek(&self, direction: Direction) -> Option<&Step<D, S>> {
        match direction {
            Direction::Undo => &self.undo,
            Direction::Redo => &self.redo,
        }
        .last()
    }

    fn stack(&mut self, direction: Direction) -> &mut Vec<Step<D, S>> {
        match direction {
            Direction::Undo => &mut self.undo,
            Direction::Redo => &mut self.redo,
        }
    }

    pub fn take(&mut self, direction: Direction) -> Option<Step<D, S>> {
        self.stack(direction).pop()
    }

    pub fn retry(&mut self, direction: Direction, step: Step<D, S>) {
        self.stack(direction).push(step);
    }

    pub fn complete(&mut self, direction: Direction, reverse: Step<D, S>) {
        self.stack(direction.reversed()).push(reverse);
    }

    pub fn last_document_mut(&mut self) -> Option<&mut D> {
        match self.undo.last_mut()? {
            Step::Document(document, _) => Some(document),
            Step::Selection(_) => None,
        }
    }

    /// The newest document entry may still need writeback even after a selection.
    pub fn take_last_document_if(
        &mut self,
        predicate: impl FnOnce(&D) -> bool,
    ) -> Option<Step<D, S>> {
        let index = self
            .undo
            .iter()
            .rposition(|step| matches!(step, Step::Document(..)))?;
        if let Step::Document(document, _) = &self.undo[index]
            && predicate(document)
        {
            return Some(self.undo.remove(index));
        }
        None
    }

    pub fn retain_mut(&mut self, mut keep: impl FnMut(&mut Step<D, S>) -> bool) {
        self.undo.retain_mut(&mut keep);
        self.redo.retain_mut(keep);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_replay_keeps_order_in_both_directions() {
        let mut history = History::<(), _>::default();
        history.record_selection(SelectionChange {
            before: [2, 1],
            after: [1, 3],
        });
        let Some(Step::Selection(selection)) = history.take(Direction::Undo) else {
            panic!("expected selection undo");
        };
        assert_eq!(selection.before, [2, 1]);
        history.complete(Direction::Undo, Step::Selection(selection.reversed()));
        let Some(Step::Selection(selection)) = history.take(Direction::Redo) else {
            panic!("expected selection redo");
        };
        assert_eq!(selection.before, [1, 3]);
    }

    #[test]
    fn new_selection_discards_only_the_selection_redo_branch() {
        let selection = || SelectionChange {
            before: 0,
            after: 1,
        };
        let mut history = History::default();
        history.complete(Direction::Undo, Step::Selection(selection()));
        history.complete(Direction::Undo, Step::Document("delete", selection()));
        history.record_selection(selection());
        assert!(matches!(
            history.take(Direction::Redo),
            Some(Step::Document("delete", _))
        ));
        assert!(history.peek(Direction::Redo).is_none());
    }
}
