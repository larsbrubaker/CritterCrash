//! Runs the pad on its own and prints the sticks: `cargo run -p critter-pad --example serve [port]`.
//! Open the printed address on a phone on the same network (or scan the QR code drawn in the
//! terminal), or the local address in a desktop browser to drive it with a mouse.

use std::time::Duration;

fn main() -> Result<(), String> {
    let port = match std::env::args().nth(1) {
        Some(text) => text
            .parse()
            .map_err(|e| format!("bad port {text:?}: {e}"))?,
        None => 0,
    };
    let pad = critter_pad::PadServer::start(port)?;
    let qr = pad.qr();
    for y in (0..qr.size + 2).step_by(2) {
        // Two module rows per text line, with a one-module light border, light on dark text.
        let line: String = (0..qr.size + 2)
            .map(|x| {
                let dark = |row: usize| row >= 1 && x >= 1 && qr.is_dark(x - 1, row - 1);
                match (dark(y), dark(y + 1)) {
                    (false, false) => '█',
                    (true, false) => '▄',
                    (false, true) => '▀',
                    (true, true) => ' ',
                }
            })
            .collect();
        println!("  {line}");
    }
    println!("phone: {}\nlocal: {}", pad.url(), pad.local_url());
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let s = pad.state();
        println!(
            "connected {:5}  left [{:+.3} {:+.3}]  right [{:+.3} {:+.3}]",
            s.connected, s.left[0], s.left[1], s.right[0], s.right[1]
        );
    }
}
