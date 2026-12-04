use std::sync::Mutex;

pub struct Counter {
    pub value: Mutex<u64>,
}
