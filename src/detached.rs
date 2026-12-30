//! Programs started and left to themselves, such as `open`.

use std::io;
use std::process::Command;
use std::thread;

/// Starts `command` without waiting for it. A thread collects it once it exits; a child nobody
/// collects stays behind as a zombie process until the app quits.
pub fn start(command: &mut Command) -> io::Result<()> {
    let mut child = command.spawn()?;
    let spawned = thread::Builder::new().name("detached".into()).spawn(move || child.wait());
    if let Err(err) = spawned {
        log::warn!("Could not wait for {:?}: {err}", command.get_program());
    }
    Ok(())
}
