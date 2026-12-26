//! Отмена изменений.

/// Сколько последних действий можно отменить.
const UNDO_LIMIT: usize = 50;

/// Прежние состояния. Одно движение с зажатой кнопкой — одна запись.
#[derive(Debug)]
pub struct History<T>(Vec<T>);

impl<T> Default for History<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> History<T> {
    pub fn remember(&mut self, state: T) {
        if self.0.len() == UNDO_LIMIT {
            self.0.remove(0);
        }
        self.0.push(state);
    }

    pub fn undo(&mut self) -> Option<T> {
        self.0.pop()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_return_in_reverse_and_are_bounded() {
        let mut history = History::default();
        (0..UNDO_LIMIT + 5).for_each(|state| history.remember(state));
        let undone: Vec<_> = std::iter::from_fn(|| history.undo()).collect();
        assert!(undone.into_iter().eq((5..UNDO_LIMIT + 5).rev()));
        assert!(history.is_empty());
    }
}
