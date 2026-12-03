use std::sync::mpsc::Sender;

pub fn subscribers(list: &[Sender<String>]) -> usize {
    list.len()
}
