//! Whoever asked to hear of one thing that happens in the game, in the order
//! they asked. The game's own threads go through them without a lock, and one
//! that asked stays until the game ends.

use std::iter;
use std::sync::OnceLock;

pub struct Listeners<T: 'static> {
    first: OnceLock<Box<Node<T>>>,
}

struct Node<T: 'static> {
    listener: T,
    next: OnceLock<Box<Node<T>>>,
}

impl<T: Copy> Default for Listeners<T> {
    fn default() -> Listeners<T> {
        Listeners::new()
    }
}

impl<T: Copy> Listeners<T> {
    pub const fn new() -> Listeners<T> {
        Listeners {
            first: OnceLock::new(),
        }
    }

    pub fn add(&self, listener: T) {
        let mut node = Box::new(Node {
            listener,
            next: OnceLock::new(),
        });
        let mut place = &self.first;
        loop {
            if let Some(taken) = place.get() {
                place = &taken.next;
                continue;
            }
            match place.set(node) {
                Ok(()) => return,
                // another one took this very place meanwhile
                Err(back) => node = back,
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = T> {
        let first = self.first.get();
        iter::successors(first, |node| node.next.get()).map(|node| node.listener)
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[test]
    fn all_who_asked_are_there_in_their_order() {
        let listeners = Listeners::new();
        assert_eq!(listeners.iter().count(), 0);
        for number in 0..20 {
            listeners.add(number);
            assert!(listeners.iter().eq(0..=number));
        }
    }

    #[test]
    fn none_is_lost_where_several_ask_at_once() {
        let listeners = Listeners::new();
        thread::scope(|scope| {
            for of in 0..4 {
                let listeners = &listeners;
                scope.spawn(move || (0..200).for_each(|number| listeners.add((of, number))));
            }
        });
        for of in 0..4 {
            let own = listeners.iter().filter(|(asked, _)| *asked == of);
            assert!(own.map(|(_, number)| number).eq(0..200));
        }
    }
}
