//! The texts that messages had.
use std::collections::{HashMap, VecDeque};

/// How many messages' texts are kept, the latest drawn ones, and how many of each.
const MOST: usize = 2000;
const MOST_OF_ONE: usize = 21;

/// The texts of messages, by what they say.
pub(super) struct Texted<T> {
    of: HashMap<u64, Vec<(String, T)>>,
    order: VecDeque<u64>,
}

impl<T> Default for Texted<T> {
    fn default() -> Self {
        Self {
            of: HashMap::new(),
            order: VecDeque::new(),
        }
    }
}

impl<T> Texted<T> {
    pub(super) fn keep(&mut self, message: u64, content: &str, copy: impl FnOnce() -> T) {
        let texts = self.of.entry(message).or_default();
        if texts.is_empty() {
            self.order.push_back(message);
        }
        if texts.iter().any(|(known, _)| known == content) {
            return;
        }
        if texts.len() >= MOST_OF_ONE {
            texts.remove(0);
        }
        texts.push((content.to_owned(), copy()));
        if self.order.len() > MOST
            && let Some(oldest) = self.order.pop_front()
        {
            self.of.remove(&oldest);
        }
    }

    pub(super) fn get(&self, message: u64, content: &str) -> Option<&T> {
        let mut texts = self.of.get(&message)?.iter();
        texts
            .find(|(known, _)| known == content)
            .map(|(_, text)| text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_copied_once_and_found_by_what_it_says() {
        let mut kept = Texted::<usize>::default();
        kept.keep(1, "a", || 1);
        kept.keep(1, "a", || unreachable!());
        kept.keep(1, "b", || 2);
        assert_eq!(kept.get(1, "a"), Some(&1));
        assert_eq!(kept.get(1, "b"), Some(&2));
        assert_eq!((kept.get(1, "c"), kept.get(2, "a")), (None, None));
    }

    #[test]
    fn the_oldest_texts_are_let_go_of() {
        let mut kept = Texted::<usize>::default();
        for id in 0..=MOST as u64 {
            kept.keep(id, "a", || 0);
        }
        assert_eq!((kept.of.len(), kept.order.len()), (MOST, MOST));
        assert!(kept.get(0, "a").is_none());
        for number in 0..=MOST_OF_ONE {
            kept.keep(9, &number.to_string(), || number);
        }
        assert_eq!(kept.of[&9].len(), MOST_OF_ONE);
        assert!(kept.get(9, &MOST_OF_ONE.to_string()).is_some());
    }
}
