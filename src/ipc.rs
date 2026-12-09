use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn socket_path() -> PathBuf {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(dir).join("tvbox-launcher.sock")
}

/// Call this at the very top of `main()`.
/// Returns `Some(reload_flag)` if this is the primary instance, or exits if already running.
pub fn init_single_instance(should_reload: bool) -> Arc<AtomicBool> {
    let sock_path = socket_path();

    // 1. Check if an existing instance is listening
    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        if should_reload {
            let _ = stream.write_all(b"reload");
            println!("Sent reload command to running instance.");
        } else {
            eprintln!("tvlauncher is already running.");
        }
        std::process::exit(0);
    }

    // 2. Remove stale socket file if a previous instance crashed
    let _ = std::fs::remove_file(&sock_path);

    let listener = UnixListener::bind(&sock_path).expect("Failed to bind single-instance socket");

    let reload_requested = Arc::new(AtomicBool::new(false));
    let flag_clone = Arc::clone(&reload_requested);

    // 3. Listen for incoming `--reload` commands in a background thread
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut buf = [0u8; 32];
            if let Ok(n) = stream.read(&mut buf) {
                if &buf[..n] == b"reload" {
                    flag_clone.store(true, Ordering::SeqCst);
                }
            }
        }
    });

    reload_requested
}
