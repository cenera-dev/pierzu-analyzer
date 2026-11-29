// swallowed_errors positive: `if let Err(_) = <expr> {}` with an empty block.
// Expected: 1 Warning on line 5 in `net::send_ping` (inline `mod net` appends `net`).
mod net {
    pub fn send_ping(sock: &std::net::UdpSocket) {
        if let Err(_) = sock.send(&[1, 2, 3]) {}
    }
}
