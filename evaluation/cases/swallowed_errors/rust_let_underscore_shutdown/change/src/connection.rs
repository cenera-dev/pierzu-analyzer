use std::net::{Shutdown, TcpStream};

pub struct Connection {
    pub stream: TcpStream,
}

impl Connection {
    pub fn close(&self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}
