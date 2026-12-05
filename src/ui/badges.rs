//! Counts shown as pills on sidebar rows, keyed by page id.
use std::{cell::RefCell, collections::HashMap};

type Listener = Box<dyn Fn(u32)>;

thread_local! {
    static COUNTS: RefCell<HashMap<String, u32>> = RefCell::new(HashMap::new());
    static LISTENERS: RefCell<HashMap<String, Vec<Listener>>> = RefCell::new(HashMap::new());
}

pub fn get(id: &str) -> u32 {
    COUNTS.with(|c| c.borrow().get(id).copied().unwrap_or(0))
}

pub fn set(id: &str, n: u32) {
    COUNTS.with(|c| c.borrow_mut().insert(id.to_string(), n));
    LISTENERS.with(|l| {
        if let Some(fs) = l.borrow().get(id) {
            fs.iter().for_each(|f| f(n));
        }
    });
}

pub fn add(id: &str, delta: u32) {
    set(id, get(id) + delta);
}

/// Call `f` now and whenever the count for `id` changes.
pub fn watch(id: &str, f: impl Fn(u32) + 'static) {
    f(get(id));
    LISTENERS.with(|l| {
        l.borrow_mut()
            .entry(id.to_string())
            .or_default()
            .push(Box::new(f))
    });
}
