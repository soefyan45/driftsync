//! One driftsync per user. The first process listens on an abstract Unix socket
//! (released by the kernel when the process dies, so no stale lock files); a second
//! launch (from the app grid, or autostart while one is already running) tells the
//! first one to show its window, then exits. No extra dependency.
use std::{
    io::{BufRead, BufReader, Write},
    os::linux::net::SocketAddrExt,
    os::unix::net::{SocketAddr, UnixListener, UnixStream},
    thread,
};
use tauri::AppHandle;

use crate::{paths, tray};

pub enum Role {
    /// This is the only instance; serve requests from later launches.
    Primary(UnixListener),
    /// Another instance is running and has been told what to do.
    Secondary,
}

fn address() -> std::io::Result<SocketAddr> {
    // Abstract names are per network namespace, not per user: include the home path.
    let home = paths::home().to_string_lossy().replace('/', "_");
    SocketAddr::from_abstract_name(format!("driftsync{home}").as_bytes())
}

/// `hidden`: launched by autostart, so an existing instance should stay in the tray.
pub fn acquire(hidden: bool) -> Role {
    let Ok(addr) = address() else { return Role::Secondary };
    if let Ok(mut stream) = UnixStream::connect_addr(&addr) {
        let _ = stream.write_all(if hidden { b"hidden\n" } else { b"show\n" });
        return Role::Secondary;
    }
    match UnixListener::bind_addr(&addr) {
        Ok(listener) => Role::Primary(listener),
        // Lost a race with another launch: let that one be the instance.
        Err(_) => Role::Secondary,
    }
}

/// Show the window when a later launch asks for it.
pub fn serve(app: AppHandle, listener: UnixListener) {
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let _ = BufReader::new(stream).read_line(&mut line);
            if line.trim() == "show" {
                tray::show_main(&app);
            }
        }
    });
}
