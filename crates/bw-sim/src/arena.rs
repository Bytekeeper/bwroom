//! Fixed tables of game objects, referred to by numeric ID, and linked lists between them.
//! Lists keep the original's exact order rules, because walking order decides the order
//! random numbers are used in.
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

pub trait Id: Copy + PartialEq {
    const NONE: Self;
    fn new(i: usize) -> Self;
    fn idx(self) -> usize;
    fn is_none(self) -> bool {
        self == Self::NONE
    }
    fn is_some(self) -> bool {
        self != Self::NONE
    }
}

macro_rules! define_id {
    ($($name:ident),*) => {$(
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        #[repr(transparent)]
        pub struct $name(pub u32);
        impl Id for $name {
            const NONE: Self = $name(u32::MAX);
            fn new(i: usize) -> Self { $name(i as u32) }
            fn idx(self) -> usize { self.0 as usize }
        }
        impl $name {
            pub const NONE: Self = $name(u32::MAX);
            pub fn is_none(self) -> bool { self == Self::NONE }
            pub fn is_some(self) -> bool { self != Self::NONE }
            pub fn idx(self) -> usize { self.0 as usize }
        }
        impl Default for $name {
            fn default() -> Self { Self::NONE }
        }
    )*};
}
define_id!(
    UnitId,
    BulletId,
    SpriteId,
    ImageId,
    OrderNodeId,
    PathId,
    ThingyId,
    RegionId,
    CreepEntryId
);

/// A table of objects indexed by an ID type.
#[derive(Clone)]
pub struct Arena<T, I> {
    pub items: Vec<T>,
    _id: PhantomData<I>,
}

impl<T, I: Id> Arena<T, I> {
    pub fn new() -> Self {
        Arena {
            items: Vec::new(),
            _id: PhantomData,
        }
    }
    pub fn with_size(n: usize) -> Self
    where
        T: Default,
    {
        let mut items = Vec::with_capacity(n);
        items.resize_with(n, T::default);
        Arena {
            items,
            _id: PhantomData,
        }
    }
    pub fn push(&mut self, v: T) -> I {
        self.items.push(v);
        I::new(self.items.len() - 1)
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

impl<T, I: Id> Default for Arena<T, I> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, I: Id> Index<I> for Arena<T, I> {
    type Output = T;
    fn index(&self, i: I) -> &T {
        &self.items[i.idx()]
    }
}
impl<T, I: Id> IndexMut<I> for Arena<T, I> {
    fn index_mut(&mut self, i: I) -> &mut T {
        &mut self.items[i.idx()]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Link<I> {
    pub prev: I,
    pub next: I,
}
impl<I: Id> Default for Link<I> {
    fn default() -> Self {
        Link {
            prev: I::NONE,
            next: I::NONE,
        }
    }
}

/// A list's first and last object. The links live in a separate table per kind of list, so
/// an object can be in several lists and a list head never borrows the objects.
///
/// Removing an object leaves its own links untouched, so a loop may remove the object it is
/// standing on and still step to the next one. `NONE` marks the end, as the original's sentinel does.
#[derive(Clone, Copy, Debug)]
pub struct List<I> {
    pub first: I,
    pub last: I,
}
impl<I: Id> Default for List<I> {
    fn default() -> Self {
        List {
            first: I::NONE,
            last: I::NONE,
        }
    }
}

pub type Links<I> = Arena<Link<I>, I>;

impl<I: Id> List<I> {
    pub fn is_empty(&self) -> bool {
        self.first.is_none()
    }
    pub fn clear(&mut self) {
        *self = List::default();
    }
    /// Inserts `v` before `pos`; `pos` of NONE means at the end.
    pub fn insert(&mut self, links: &mut Links<I>, pos: I, v: I) {
        let prev = if pos.is_none() {
            self.last
        } else {
            links[pos].prev
        };
        if pos.is_none() {
            self.last = v
        } else {
            links[pos].prev = v
        }
        if prev.is_none() {
            self.first = v
        } else {
            links[prev].next = v
        }
        links[v] = Link { prev, next: pos };
    }
    pub fn push_back(&mut self, links: &mut Links<I>, v: I) {
        self.insert(links, I::NONE, v);
    }
    pub fn push_front(&mut self, links: &mut Links<I>, v: I) {
        let first = self.first;
        self.insert(links, first, v);
    }
    pub fn remove(&mut self, links: &mut Links<I>, v: I) {
        let Link { prev, next } = links[v];
        if prev.is_none() {
            self.first = next
        } else {
            links[prev].next = next
        }
        if next.is_none() {
            self.last = prev
        } else {
            links[next].prev = prev
        }
    }
    pub fn pop_front(&mut self, links: &mut Links<I>) {
        let first = self.first;
        self.remove(links, first);
    }
    pub fn pop_back(&mut self, links: &mut Links<I>) {
        let last = self.last;
        self.remove(links, last);
    }
    /// The original's `bw_insert_list`: into second place, or first if the list is empty.
    pub fn bw_insert(&mut self, links: &mut Links<I>, v: I) {
        if self.is_empty() {
            self.push_front(links, v);
        } else {
            let second = links[self.first].next;
            self.insert(links, second, v);
        }
    }
    /// All objects in order, for loops whose body does not change this list.
    pub fn to_vec(&self, links: &Links<I>) -> Vec<I> {
        let mut out = Vec::new();
        let mut it = self.first;
        while it.is_some() {
            out.push(it);
            it = links[it].next;
        }
        out
    }
}

/// Hands out objects in the original's order: index 0 first, then counting down from the top.
/// Unit numbers are part of the game state, so this order has to match exactly.
#[derive(Clone)]
pub struct Pool<I> {
    pub free: List<I>,
    pub size: usize,
    pub max_size: usize,
    pub granularity: usize,
}

impl<I: Id> Pool<I> {
    pub fn new(max_size: usize, granularity: usize) -> Self {
        Pool {
            free: List::default(),
            size: 0,
            max_size,
            granularity,
        }
    }
    fn grow(&mut self, links: &mut Links<I>) {
        let n = self.granularity.min(self.max_size - self.size);
        for _ in 0..n {
            let index = if self.size == 0 {
                0
            } else {
                self.max_size - self.size
            };
            self.free.push_back(links, I::new(index));
            self.size += 1;
        }
    }
    /// The next free object without taking it, or NONE when the table is full.
    pub fn top(&mut self, links: &mut Links<I>) -> I {
        if self.free.is_empty() {
            if self.size == self.max_size {
                return I::NONE;
            }
            self.grow(links);
        } else if self.size != self.max_size && links[self.free.first].next.is_none() {
            self.grow(links);
        }
        self.free.first
    }
    pub fn pop(&mut self, links: &mut Links<I>) {
        self.free.pop_front(links);
    }
    pub fn push(&mut self, links: &mut Links<I>, v: I) {
        self.free.bw_insert(links, v);
    }
    /// The object with this index if it has been handed out or prepared yet.
    pub fn try_get(&self, index: usize) -> I {
        let position = if index == 0 {
            0
        } else {
            self.max_size.wrapping_sub(index)
        };
        if self.size <= position {
            I::NONE
        } else {
            I::new(index)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links() -> Links<UnitId> {
        Arena::with_size(10)
    }

    #[test]
    fn pool_counts_down_and_grows_before_the_last_free_object() {
        let mut l: Links<UnitId> = Arena::with_size(100);
        let mut p: Pool<UnitId> = Pool::new(100, 2);
        assert_eq!(p.top(&mut l), UnitId(0));
        p.pop(&mut l);
        assert_eq!(p.top(&mut l), UnitId(99));
        assert_eq!(p.size, 4); // one free object left, so another block was prepared
    }

    #[test]
    fn returned_objects_go_second_in_the_free_list() {
        let mut l = links();
        let mut f = List::default();
        f.push_back(&mut l, UnitId(1));
        f.push_back(&mut l, UnitId(2));
        f.bw_insert(&mut l, UnitId(3));
        assert_eq!(f.to_vec(&l), vec![UnitId(1), UnitId(3), UnitId(2)]);
    }

    #[test]
    fn a_removed_object_still_points_to_its_old_successor() {
        let mut l = links();
        let mut f = List::default();
        f.push_back(&mut l, UnitId(1));
        f.push_back(&mut l, UnitId(2));
        f.remove(&mut l, UnitId(1));
        assert_eq!(l[UnitId(1)].next, UnitId(2));
    }
}
