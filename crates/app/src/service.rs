//! Bridge between docker-core's std-mpsc service thread and GPUI.

use std::path::PathBuf;

use docker_core::{Event, Request, ServiceHandle, Wake};

/// Re-create the async wake receiver after `connect`. See `connect_split`.
pub fn connect_split(socket: Option<PathBuf>) -> (ServiceHandle, async_channel::Receiver<()>) {
    let (wake_tx, wake_rx) = async_channel::bounded::<()>(1);
    let wake: Wake = std::sync::Arc::new(move || {
        let _ = wake_tx.try_send(());
    });
    (docker_core::spawn(socket, wake), wake_rx)
}

pub fn drain(handle: &ServiceHandle, cap: usize) -> Vec<Event> {
    let mut out = Vec::new();
    while out.len() < cap {
        match handle.try_recv() {
            Some(ev) => out.push(ev),
            None => break,
        }
    }
    out
}

pub fn send(handle: &ServiceHandle, req: Request) {
    handle.send(req);
}
