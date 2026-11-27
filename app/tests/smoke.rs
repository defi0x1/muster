//! The app starts, starts the broker, passes the health check, and quits cleanly through the
//! same stop path as the menu bar's Quit: nothing left holding the data folder.
//! Needs the `muster` binary: `cargo build -p muster` in the repo root (or MUSTER_BIN).

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

fn muster_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("MUSTER_BIN") {
        return PathBuf::from(p);
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    ["target/release/muster", "target/debug/muster"]
        .iter()
        .map(|p| root.join(p))
        .find(|p| p.exists())
        .unwrap_or_else(|| panic!("build muster first: cargo build -p muster"))
}

#[test]
#[allow(clippy::unwrap_used, clippy::expect_used)]
fn starts_passes_health_and_quits_cleanly() {
    let data = std::env::temp_dir().join(format!("muster-app-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let mut child = Command::new(env!("CARGO_BIN_EXE_muster-app"))
        .arg("--smoke")
        .arg(&data)
        .env("MUSTER_BIN", muster_bin())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(90);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("the app did not quit");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let out = std::io::read_to_string(child.stdout.take().unwrap()).unwrap();
    assert!(status.success(), "{status}: {out}");
    let port: u16 = out
        .lines()
        .find_map(|l| l.strip_prefix("smoke: healthy on "))
        .expect(&out)
        .trim()
        .parse()
        .unwrap();

    // Quit stopped the broker: the port is closed and the data folder's lock is free.
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .open(data.join("broker.lock"))
        .unwrap();
    lock.try_lock()
        .expect("a broker still holds the data folder");
    std::fs::remove_dir_all(&data).unwrap();
}
