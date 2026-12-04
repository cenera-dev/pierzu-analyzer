use std::sync::mpsc::Sender;

pub fn subscribers(list: &[Sender<String>]) -> usize {
    list.len()
}

pub fn broadcast(list: &[Sender<String>], message: &str) {
    for subscriber in list {
        match subscriber.send(message.to_owned()) {
            Ok(()) => {}
            Err(..) => (),
        }
    }
}
