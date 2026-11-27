//! `cargo xtask e2e`: the owner's test script, end to end, with no manual step.
//!
//! The macOS app starts the broker (fake forge) and one worker; three more workers run in a pty
//! each, like terminal tabs. Playwright then drives the website (web/e2e/owner.e2e.ts). Agents and
//! the communicator are the scripted fakes from the tests, so a run is repeatable and costs no
//! quota. At the end the app quits, the tabs close, and nothing may be left running.
//! The run folder (logs, screenshots, results.md) is printed; it is outside the repository.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct Row {
    step: String,
    ok: bool,
    kind: String,
    evidence: String,
}

struct Run {
    dir: PathBuf,
    rows: Vec<Row>,
}

impl Run {
    fn row(&mut self, step: &str, kind: &str, r: Result<String, String>) -> bool {
        let ok = r.is_ok();
        let evidence = r.unwrap_or_else(|e| e);
        eprintln!("{} {step}: {evidence}", if ok { "pass" } else { "FAIL" });
        self.rows.push(Row {
            step: step.into(),
            ok,
            kind: kind.into(),
            evidence,
        });
        ok
    }
}

pub fn run(no_build: bool) -> ExitCode {
    let root = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("muster-e2e-{stamp}"));
    let mut run = Run {
        dir: dir.clone(),
        rows: Vec::new(),
    };
    eprintln!("e2e run folder: {}", dir.display());

    if !no_build {
        let built = crate::build() == ExitCode::SUCCESS
            && crate::run(
                "cargo",
                &["build", "--release", "--manifest-path", "app/Cargo.toml"],
            );
        run.row(
            "0. Build: web UI, muster, the app",
            "real",
            if built {
                Ok("cargo xtask build + app".into())
            } else {
                Err("build failed".into())
            },
        );
        if !built {
            return finish(&run);
        }
    }

    let muster = root.join("target/release/muster");
    let app_bin = root.join("app/target/release/muster-app");
    let agent = root.join("crates/worker/tests/fake_agent.py");
    let communicator = root.join("crates/broker/tests/fake-claude.py");
    let data = dir.join("data");
    let workers = dir.join("workers");
    for d in [&data, &dir.join("logs"), &dir.join("agents")] {
        if let Err(e) = std::fs::create_dir_all(d) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }
    for w in ["app-worker", "coder", "reviewer", "tester"] {
        let _ = std::fs::create_dir_all(workers.join(w));
    }
    let env = |c: &mut Command| {
        c.env("MUSTER_AGENT_CMD", &agent)
            .env("MUSTER_COMMUNICATOR_CMD", &communicator)
            .env("MUSTER_BIN", &muster);
    };

    // The app: the broker and one worker, from a settings file (never the person's own).
    let settings = dir.join("app-settings.json");
    let json = format!(
        "{{\"data\":{:?},\"worker_folder\":{:?}}}",
        data.display().to_string(),
        workers.join("app-worker").display().to_string()
    );
    let _ = std::fs::write(&settings, json);
    let mut cmd = Command::new(&app_bin);
    cmd.arg("--settings").arg(&settings);
    env(&mut cmd);
    let mut app = match log_to(cmd, &dir.join("logs/app.log")).and_then(|mut c| {
        c.spawn()
            .map_err(|e| format!("cannot start {}: {e}", app_bin.display()))
    }) {
        Ok(c) => c,
        Err(e) => {
            run.row(
                "A. The app starts the broker and its worker",
                "real app",
                Err(e),
            );
            return finish(&run);
        }
    };
    let port = wait_for_port(&data, Duration::from_secs(60));
    let ok = run.row(
        "A. The app starts the broker and its worker",
        "real app (window hidden), real broker",
        port.ok_or_else(|| "no healthy broker in 60 s (see logs/app.log, data/logs/)".into())
            .map(|p| format!("broker on 127.0.0.1:{p}, started by the app")),
    );
    let Some(port) = port.filter(|_| ok) else {
        stop(&mut app, "TERM");
        return finish(&run);
    };

    // Three terminal tabs: `muster worker` in a pty each (script gives it a terminal).
    let mut tabs: Vec<(String, Child)> = Vec::new();
    for w in ["coder", "reviewer", "tester"] {
        let mut cmd = Command::new("script");
        // -F: flush the transcript at once, so the pairing code is readable when it shows.
        cmd.arg("-q")
            .arg("-F")
            .arg(dir.join(format!("logs/{w}.tty")))
            .arg(&muster)
            .arg("worker")
            .arg("--broker")
            .arg(format!("ws://127.0.0.1:{port}/worker"))
            .arg("--folder")
            .arg(workers.join(w));
        env(&mut cmd);
        // stdin stays open (piped) like a tab's keyboard; output goes to the .tty file.
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match cmd.spawn() {
            Ok(c) => tabs.push((w.into(), c)),
            Err(e) => {
                run.row(
                    "B. Three terminal tabs run `muster worker`",
                    "real",
                    Err(e.to_string()),
                );
            }
        }
    }
    run.row(
        "B. Three terminal tabs run `muster worker`",
        "real workers in a pty",
        Ok(format!("{} tabs: coder, reviewer, tester", tabs.len())),
    );
    let tester = tabs
        .iter()
        .find(|(n, _)| n == "tester")
        .map(|(_, c)| c.id())
        .unwrap_or(0);

    // The website, as the owner would use it.
    let pw = Command::new("pnpm")
        .args([
            "--dir",
            "web",
            "exec",
            "playwright",
            "test",
            "-c",
            "e2e/playwright.config.ts",
        ])
        .env("MUSTER_URL", format!("http://127.0.0.1:{port}"))
        .env("E2E_DIR", &dir)
        .env("E2E_TESTER_PID", tester.to_string())
        .env("MUSTER_BIN", &muster)
        .status();
    let web_rows = std::fs::read_to_string(dir.join("results.json")).unwrap_or_default();
    match serde_json::from_str::<Vec<serde_json::Value>>(&web_rows) {
        Ok(rows) => {
            for r in rows {
                let s = |k: &str| r.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                run.rows.push(Row {
                    step: s("step"),
                    ok: r.get("ok").and_then(|v| v.as_bool()).unwrap_or(false),
                    kind: s("kind"),
                    evidence: s("evidence"),
                });
            }
        }
        Err(_) => {
            run.row(
                "Website steps (Playwright)",
                "real UI",
                Err(format!("no results.json (playwright: {pw:?})")),
            );
        }
    }

    // Quit the app the way Activity Monitor or the menu does: its children stop with it.
    stop(&mut app, "TERM");
    let app_worker_gone = wait_until(Duration::from_secs(20), || {
        pgrep(&workers.join("app-worker")).is_empty()
    });
    let broker_gone = wait_until(Duration::from_secs(10), || {
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err()
    });
    run.row(
        "C. Quit the app: broker and its worker stop",
        "real app",
        if broker_gone && app_worker_gone {
            Ok(format!("port {port} closed, app worker gone"))
        } else {
            Err(format!(
                "broker stopped: {broker_gone}, app worker stopped: {app_worker_gone}"
            ))
        },
    );

    // Close the remaining tabs (SIGHUP, like closing a terminal window).
    for (_, c) in tabs.iter_mut() {
        stop(c, "HUP");
    }
    let clean = wait_until(Duration::from_secs(20), || pgrep(&dir).is_empty());
    let left = pgrep(&dir);
    run.row(
        "D. No stray processes",
        "real",
        if clean {
            Ok("nothing left whose command line names the run folder".into())
        } else {
            Err(format!("left running: {}", left.join("; ")))
        },
    );
    finish(&run)
}

fn log_to(mut cmd: Command, log: &Path) -> Result<Command, String> {
    let f = std::fs::File::create(log).map_err(|e| e.to_string())?;
    let g = f.try_clone().map_err(|e| e.to_string())?;
    cmd.stdout(f).stderr(g).stdin(Stdio::null());
    Ok(cmd)
}

/// The port in the data folder's lock file, once the broker answers on it.
fn wait_for_port(data: &Path, wait: Duration) -> Option<u16> {
    let end = Instant::now() + wait;
    while Instant::now() < end {
        if let Some(p) = std::fs::read_to_string(data.join("broker.lock"))
            .ok()
            .and_then(|s| s.trim().parse::<u16>().ok())
            && health(p)
        {
            return Some(p);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

fn health(port: u16) -> bool {
    use std::io::Read;
    let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", port)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let req =
        format!("GET /api/health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if s.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out.starts_with("HTTP/1.1 200")
}

fn stop(c: &mut Child, sig: &str) {
    let _ = Command::new("kill")
        .arg(format!("-{sig}"))
        .arg(c.id().to_string())
        .status();
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        if matches!(c.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = c.kill();
    let _ = c.wait();
}

fn wait_until(wait: Duration, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + wait;
    loop {
        if f() {
            return true;
        }
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Processes whose command line names this path.
fn pgrep(path: &Path) -> Vec<String> {
    let out = Command::new("pgrep")
        .arg("-fl")
        .arg(path)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    out.lines().map(String::from).collect()
}

fn finish(run: &Run) -> ExitCode {
    let pass = run.rows.iter().filter(|r| r.ok).count();
    let fail = run.rows.len() - pass;
    let mut md = format!(
        "e2e: {pass} passed, {fail} failed\n\n| Step | Result | Real or fake | Evidence |\n|---|---|---|---|\n"
    );
    for r in &run.rows {
        md.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            r.step,
            if r.ok { "Pass" } else { "Fail" },
            r.kind,
            r.evidence.replace('|', "/")
        ));
    }
    let _ = std::fs::write(run.dir.join("results.md"), &md);
    println!("{md}");
    println!("run folder: {}", run.dir.display());
    if fail == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
