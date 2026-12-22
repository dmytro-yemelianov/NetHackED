//! Slots that are reused after a collection.

pub struct Arena<T> {
    items: Vec<Option<T>>,
    free: Vec<u32>,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Arena {
            items: Vec::new(),
            free: Vec::new(),
        }
    }
}

impl<T> Arena<T> {
    pub fn add(&mut self, item: T) -> u32 {
        match self.free.pop() {
            Some(i) => {
                self.items[i as usize] = Some(item);
                i
            }
            None => {
                self.items.push(Some(item));
                (self.items.len() - 1) as u32
            }
        }
    }

    pub fn get(&self, id: u32) -> Option<&T> {
        self.items.get(id as usize)?.as_ref()
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut T> {
        self.items.get_mut(id as usize)?.as_mut()
    }

    pub fn slots(&self) -> usize {
        self.items.len()
    }

    pub fn live(&self) -> usize {
        self.items.len() - self.free.len()
    }

    /// Frees every live slot that `keep` does not mark.
    pub fn sweep(&mut self, keep: &[bool]) {
        for (i, slot) in self.items.iter_mut().enumerate() {
            if slot.is_some() && !keep.get(i).copied().unwrap_or(false) {
                *slot = None;
                self.free.push(i as u32);
            }
        }
    }
}
