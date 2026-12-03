//! Whether something listens on a local port, checked off the UI thread: a dev server's chip
//! shows only while its server is up. Ports nobody asked about for a while stop being checked.

use std::collections::HashMap;
use std::net::{SocketAddr, TcpStream};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

const EVERY: Duration = Duration::from_secs(2);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(200);
/// A port no one asked about for this long is dropped.
const FORGET_AFTER: Duration = Duration::from_secs(15);

struct Probe {
    listening: bool,
    asked_at: Instant,
}

fn ports() -> &'static Mutex<HashMap<u16, Probe>> {
    static PORTS: OnceLock<Mutex<HashMap<u16, Probe>>> = OnceLock::new();
    PORTS.get_or_init(Default::default)
}

/// Starts the checking thread; `ctx` repaints when a port opens or closes.
pub fn start(ctx: egui::Context) {
    let spawned = thread::Builder::new().name("port-probe".into()).spawn(move || {
        loop {
            let wanted: Vec<u16> = {
                let mut ports = ports().lock().unwrap_or_else(PoisonError::into_inner);
                ports.retain(|_, p| p.asked_at.elapsed() < FORGET_AFTER);
                ports.keys().copied().collect()
            };
            let mut changed = false;
            for port in wanted {
                let up = open(port);
                let mut ports = ports().lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(probe) = ports.get_mut(&port).filter(|p| p.listening != up) {
                    probe.listening = up;
                    changed = true;
                }
            }
            if changed {
                ctx.request_repaint();
            }
            thread::sleep(EVERY);
        }
    });
    if let Err(err) = spawned {
        log::warn!("No port checks: {err}");
    }
}

/// Whether `port` took a connection at the last check; asking keeps it checked.
pub fn listening(port: u16) -> bool {
    let mut ports = ports().lock().unwrap_or_else(PoisonError::into_inner);
    let probe = ports.entry(port).or_insert(Probe { listening: false, asked_at: Instant::now() });
    probe.asked_at = Instant::now();
    probe.listening
}

/// A dev server may listen on IPv4 or only on IPv6 loopback.
fn open(port: u16) -> bool {
    let addresses: [SocketAddr; 2] = [([127, 0, 0, 1], port).into(), ([0, 0, 0, 0, 0, 0, 0, 1], port).into()];
    addresses.iter().any(|address| TcpStream::connect_timeout(address, CONNECT_TIMEOUT).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listening_port_is_open_and_a_closed_one_is_not() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(open(port));
        drop(listener);
        // Tests running alongside may be handed a freed port at once, so look for one that
        // stays closed rather than trusting the first.
        let closed = (0..5).any(|_| {
            let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
            !open(port)
        });
        assert!(closed, "every freed port answered");
    }
}
