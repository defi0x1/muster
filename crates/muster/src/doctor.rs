//! `muster doctor`: checks what Muster needs on this Mac, one line each, with one action to fix.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// The oldest git with `merge-tree --write-tree`, which the fake forge uses to merge.
const GIT_MIN: (u32, u32) = (2, 38);

#[derive(clap::Args)]
pub struct Args {
    /// The broker's port to check.
    #[arg(long, default_value_t = 7777)]
    port: u16,
    /// The broker's data folder to check. Default: ~/.muster/broker
    #[arg(long)]
    data: Option<PathBuf>,
    /// The worker folder to check. Default: the current folder.
    #[arg(long)]
    folder: Option<PathBuf>,
    /// Also check that Claude Code is signed in. This sends one small request to Claude.
    #[arg(long)]
    login_check: bool,
}

/// Run every check, print one line each. Ok(true) when nothing needs fixing.
pub fn run(args: Args) -> bool {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut all_ok = true;
    let mut line = |label: &str, r: Result<String, String>| match r {
        Ok(detail) => println!("ok    {label}: {detail}"),
        Err(fix) => {
            all_ok = false;
            println!("fix:  {label}: {fix}");
        }
    };

    let claude = claude_version();
    let claude_found = claude.is_ok();
    line("claude", claude);
    if claude_found {
        if args.login_check {
            line("claude login", claude_login());
        } else {
            println!(
                "note  claude login: not checked (it costs one request). Run `muster doctor --login-check`, \
                 or run `claude` and see that it does not ask you to sign in."
            );
        }
    }
    line("git", git_version());
    line(&format!("port {}", args.port), port(args.port));
    let data = args
        .data
        .or_else(|| home.as_ref().map(|h| h.join(".muster").join("broker")));
    match data {
        Some(d) => line(&format!("data folder {}", d.display()), data_dir(&d)),
        None => line(
            "data folder",
            Err("HOME is not set: pass --data <folder>".into()),
        ),
    }
    let folder = match args.folder {
        Some(f) => Ok(f),
        None => std::env::current_dir().map_err(|e| format!("cannot read the current folder: {e}")),
    };
    match folder {
        Ok(f) => line(
            &format!("worker folder {}", f.display()),
            worker_folder(&f, home.as_deref()),
        ),
        Err(e) => line("worker folder", Err(e)),
    }
    println!("note  pnpm and Rust are only needed to build Muster, not to run it.");
    all_ok
}

/// The first `x.y` version in a tool's `--version` output, as (major, minor).
pub fn parse_version(out: &str) -> Option<(u32, u32)> {
    out.split_whitespace().find_map(|word| {
        let mut parts = word.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts
            .next()?
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .ok()?;
        Some((major, minor))
    })
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn claude_version() -> Result<String, String> {
    output("claude", &["--version"]).ok_or_else(|| {
        "`claude` is not on PATH. Install Claude Code (https://claude.com/claude-code), then run `claude` once to sign in."
            .into()
    })
}

fn claude_login() -> Result<String, String> {
    let out = output(
        "claude",
        &["-p", "--model", "haiku", "reply ok", "--max-turns", "1"],
    );
    match out {
        Some(_) => Ok("signed in".into()),
        None => Err("Claude Code is not signed in. Run `claude`, then `/login`.".into()),
    }
}

fn git_version() -> Result<String, String> {
    let out = output("git", &["--version"])
        .ok_or("`git` is not on PATH. Run `xcode-select --install` or `brew install git`.")?;
    match parse_version(&out) {
        Some(v) if v >= GIT_MIN => Ok(out),
        Some((a, b)) => Err(format!(
            "git {a}.{b} is too old: Muster needs {}.{} or newer (for `merge-tree --write-tree`). Run `brew install git`.",
            GIT_MIN.0, GIT_MIN.1
        )),
        None => Err(format!(
            "cannot read the git version from {out:?}. Install git 2.38 or newer."
        )),
    }
}

#[derive(Debug, PartialEq)]
pub enum Port {
    Free,
    Muster,
    Busy,
}

/// Whether the broker can bind 127.0.0.1:`port`, or a Muster broker already runs there.
pub fn check_port(port: u16, wait: Duration) -> Port {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    if TcpListener::bind(addr).is_ok() {
        return Port::Free;
    }
    if answers_as_muster(addr, wait).unwrap_or(false) {
        Port::Muster
    } else {
        Port::Busy
    }
}

/// GET /api/me: a Muster broker answers with JSON that has `signed_in`.
fn answers_as_muster(addr: SocketAddr, wait: Duration) -> std::io::Result<bool> {
    let mut s = TcpStream::connect_timeout(&addr, wait)?;
    s.set_read_timeout(Some(wait))?;
    s.set_write_timeout(Some(wait))?;
    // The broker serves only `Host: 127.0.0.1:<port>` (DNS-rebinding check).
    let req = format!(
        "GET /api/me HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        addr.port()
    );
    s.write_all(req.as_bytes())?;
    let mut body = Vec::new();
    s.take(64 * 1024).read_to_end(&mut body)?;
    let text = String::from_utf8_lossy(&body);
    Ok(text.starts_with("HTTP/1.1 200") && text.contains("\"signed_in\""))
}

fn port(port: u16) -> Result<String, String> {
    match check_port(port, Duration::from_secs(2)) {
        Port::Free => Ok("free on 127.0.0.1".into()),
        Port::Muster => Ok(format!(
            "a Muster broker already runs here: open http://127.0.0.1:{port}"
        )),
        Port::Busy => Err(format!(
            "another program uses 127.0.0.1:{port}. Find it with `lsof -i :{port}` and stop it, \
             or run `muster broker --port <other>` and `muster worker --broker ws://127.0.0.1:<other>/worker`."
        )),
    }
}

/// Writable: create and remove a file in the folder, or in the nearest folder that exists.
fn writable(dir: &Path) -> bool {
    let Some(existing) = dir.ancestors().find(|a| a.is_dir()) else {
        return false;
    };
    let probe = existing.join(format!(".muster-doctor-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

fn data_dir(dir: &Path) -> Result<String, String> {
    if dir.exists() && !dir.is_dir() {
        return Err(format!(
            "{} is a file, not a folder. Move it, or run the broker with `--data <folder>`.",
            dir.display()
        ));
    }
    if !writable(dir) {
        return Err(format!(
            "cannot write there. Run `chmod u+w {}`, or run the broker with `--data <folder>`.",
            dir.display()
        ));
    }
    Ok(if dir.is_dir() {
        "writable".into()
    } else {
        "will be created when the broker starts".into()
    })
}

fn worker_folder(dir: &Path, home: Option<&Path>) -> Result<String, String> {
    let example = "Make an empty folder for it, for example `mkdir -p ~/muster-workers/one && cd ~/muster-workers/one`.";
    if !dir.is_dir() {
        return Err(format!("it does not exist. {example}"));
    }
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    if home.and_then(|h| h.canonicalize().ok()).as_deref() == Some(dir.as_path()) {
        return Err(format!(
            "this is your home folder; a worker needs a folder of its own. {example}"
        ));
    }
    if let Some(top) = output(
        "git",
        &["-C", &dir.to_string_lossy(), "rev-parse", "--show-toplevel"],
    ) {
        return Err(format!(
            "it is inside the Git repository {top}. A worker gets its own clone, so use a folder outside any repository. {example}"
        ));
    }
    if !writable(&dir) {
        return Err(format!(
            "cannot write there. Run `chmod u+w {}`, or pick another folder.",
            dir.display()
        ));
    }
    Ok("good for `muster worker`".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(
            parse_version("git version 2.39.5 (Apple Git-154)"),
            Some((2, 39))
        );
        assert_eq!(parse_version("git version 2.56.1"), Some((2, 56)));
        assert_eq!(parse_version("2.1.332 (Claude Code)"), Some((2, 1)));
        assert_eq!(parse_version("git version 2.38.0.windows.1"), Some((2, 38)));
        assert_eq!(parse_version("git version 3.0"), Some((3, 0)));
        assert_eq!(parse_version("git version"), None);
        assert_eq!(parse_version(""), None);
        assert!(parse_version("git version 2.37.9").unwrap() < GIT_MIN);
        assert!(parse_version("git version 2.38.0").unwrap() >= GIT_MIN);
    }

    #[test]
    fn busy_port() {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let p = l.local_addr().unwrap().port();
        assert_eq!(check_port(p, Duration::from_millis(200)), Port::Busy);
        drop(l);
        assert_eq!(check_port(p, Duration::from_millis(200)), Port::Free);
    }

    #[test]
    fn muster_port() {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let p = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf).unwrap();
            let body = r#"{"signed_in":false,"user":null}"#;
            write!(
                s,
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        assert_eq!(check_port(p, Duration::from_secs(2)), Port::Muster);
        t.join().unwrap();
    }

    #[test]
    fn home_is_not_a_worker_folder() {
        let d = tempfile_dir();
        assert!(worker_folder(&d, Some(&d)).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    fn tempfile_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("muster-doctor-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
