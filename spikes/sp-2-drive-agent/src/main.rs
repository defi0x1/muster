//! SP-2 spike: drive interactive Claude Code in a pty we own.
//!
//! `sp2-drive drive [opts]`  runs one session, logs events to <out>/events.jsonl
//! `sp2-drive hook`          the command hook: stdin JSON -> unix socket -> stdout reply
//!
//! Spike code. Not production quality on purpose.

use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("hook") => hook(),
        Some("drive") => drive(&args[2..]),
        _ => eprintln!("usage: sp2-drive drive|hook"),
    }
}

/// Command hook. Forwards stdin to $MUSTER_SOCK, prints whatever the worker replies.
/// If the worker is not there, prints nothing and exits 0 (= no decision, normal flow).
fn hook() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok();
    let Ok(sock) = std::env::var("MUSTER_SOCK") else { return };
    let Ok(mut v) = serde_json::from_str::<Value>(&input) else { return };
    v["_hook_sent_ms"] = json!(now_ms() as u64);
    // T-02 probe: report whether a repo `env` setting reached this process.
    if let Ok(x) = std::env::var("T02_CANARY_ENV") {
        v["_t02_env"] = json!(x);
    }
    let Ok(mut s) = UnixStream::connect(&sock) else { return };
    let _ = writeln!(s, "{}", v);
    let _ = s.shutdown(std::net::Shutdown::Write);
    let mut reply = String::new();
    let _ = s.read_to_string(&mut reply);
    print!("{}", reply);
}

struct Opts {
    cwd: PathBuf,
    out: PathBuf,
    prompt: String,
    approve: String, // website-allow | website-deny | website-silent | tab-yes | tab-no | none
    silent_wait_s: u64,
    extra: Vec<String>,
    timeout_s: u64,
    kill_after_bash_s: Option<u64>,
    resize: bool,
    tab_delay_ms: u64,
    hard_kill: bool,
}

fn parse(a: &[String]) -> Opts {
    let mut o = Opts {
        cwd: ".".into(),
        out: "out".into(),
        prompt: "create hello.txt containing hi".into(),
        approve: "website-allow".into(),
        silent_wait_s: 8,
        extra: vec![],
        timeout_s: 120,
        kill_after_bash_s: None,
        resize: false,
        tab_delay_ms: 1000,
        hard_kill: false,
    };
    let mut i = 0;
    while i < a.len() {
        let v = a.get(i + 1).cloned().unwrap_or_default();
        match a[i].as_str() {
            "--cwd" => o.cwd = v.into(),
            "--out" => o.out = v.into(),
            "--prompt" => o.prompt = v,
            "--approve" => o.approve = v,
            "--silent-wait" => o.silent_wait_s = v.parse().unwrap(),
            "--tab-delay-ms" => o.tab_delay_ms = v.parse().unwrap(),
            "--timeout" => o.timeout_s = v.parse().unwrap(),
            "--kill-after-bash" => o.kill_after_bash_s = Some(v.parse().unwrap()),
            "--hard-kill" => {
                o.hard_kill = true;
                i += 1;
                continue;
            }
            "--resize" => {
                o.resize = true;
                i += 1;
                continue;
            }
            "--" => {
                o.extra = a[i + 1..].to_vec();
                break;
            }
            x => panic!("unknown arg {x}"),
        }
        i += 2;
    }
    o
}

struct Log {
    f: Mutex<File>,
    t0: Instant,
}
impl Log {
    fn ev(&self, src: &str, mut v: Value) {
        v["_src"] = json!(src);
        v["_t"] = json!(self.t0.elapsed().as_millis() as u64);
        v["_recv_ms"] = json!(now_ms() as u64);
        let line = v.to_string();
        writeln!(self.f.lock().unwrap(), "{line}").unwrap();
        // short console line
        let name = v.get("hook_event_name").or(v.get("what")).cloned().unwrap_or(json!(""));
        eprintln!("[{:>6}ms] {src} {}", self.t0.elapsed().as_millis(), name);
    }
}

#[derive(Default)]
struct Shared {
    events: Vec<Value>,
    transcript: Option<String>,
    perm_prompt_shown: bool,
}

fn drive(a: &[String]) {
    let o = parse(a);
    fs::create_dir_all(&o.out).unwrap();
    let log = Arc::new(Log {
        f: Mutex::new(File::create(o.out.join("events.jsonl")).unwrap()),
        t0: Instant::now(),
    });
    let shared = Arc::new(Mutex::new(Shared::default()));

    // --- hook socket (one per session) ---
    // unix socket paths are limited to 104 bytes on macOS: keep them short
    let sock = std::env::temp_dir().join(format!("sp2-{}.sock", o.out.file_name().unwrap().to_string_lossy()));
    let _ = fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).unwrap();
    {
        let (log, shared, approve, wait) =
            (log.clone(), shared.clone(), o.approve.clone(), o.silent_wait_s);
        thread::spawn(move || {
            for conn in listener.incoming() {
                let Ok(mut conn) = conn else { continue };
                let (log, shared, approve) = (log.clone(), shared.clone(), approve.clone());
                thread::spawn(move || {
                    let mut line = String::new();
                    BufReader::new(conn.try_clone().unwrap()).read_line(&mut line).ok();
                    let v: Value = serde_json::from_str(&line).unwrap_or(json!({"raw": line}));
                    log.ev("hook", v.clone());
                    let name = v["hook_event_name"].as_str().unwrap_or("").to_string();
                    {
                        let mut s = shared.lock().unwrap();
                        if s.transcript.is_none() {
                            s.transcript = v["transcript_path"].as_str().map(String::from);
                        }
                        s.events.push(v.clone());
                    }
                    let reply = if name == "PermissionRequest" {
                        // simulated website
                        match approve.as_str() {
                            "website-allow" | "website-deny" => {
                                thread::sleep(Duration::from_millis(1500)); // human on website
                                let b = if approve == "website-allow" { "allow" } else { "deny" };
                                let mut d = json!({"behavior": b});
                                if b == "deny" {
                                    d["message"] = json!("Denied from the website");
                                }
                                log.ev("driver", json!({"what": format!("website answered {b}")}));
                                json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": d}}).to_string()
                            }
                            "website-silent" => {
                                // website never answers: hold the hook, then pass through
                                thread::sleep(Duration::from_secs(wait));
                                log.ev("driver", json!({"what": "website silent, hook passes through"}));
                                String::new()
                            }
                            _ => String::new(), // pass through at once
                        }
                    } else {
                        String::new()
                    };
                    let _ = conn.write_all(reply.as_bytes());
                });
            }
        });
    }

    // --- pty ---
    let pty = native_pty_system();
    let (mut rows, mut cols) = (40u16, 100u16);
    let pair = pty
        .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
        .unwrap();
    let mut cmd = CommandBuilder::new("/Users/0x1/.local/bin/claude");
    for x in &o.extra {
        cmd.arg(x);
    }
    cmd.cwd(&o.cwd);
    // env allowlist: drop everything else (a parent Claude Code leaks CLAUDE_CODE_* vars that
    // turn off transcript saving and carry tokens)
    cmd.env_clear();
    for k in ["HOME", "USER", "LOGNAME", "PATH", "SHELL", "LANG", "TMPDIR"] {
        if let Ok(v) = std::env::var(k) {
            cmd.env(k, v);
        }
    }
    cmd.env("MUSTER_SOCK", &sock);
    cmd.env("TERM", "xterm-256color");
    let mut child = pair.slave.spawn_command(cmd).unwrap();
    drop(pair.slave);
    let pid = child.process_id().unwrap() as i32;
    log.ev("driver", json!({"what": "spawned", "pid": pid, "args": o.extra}));

    let parser = Arc::new(Mutex::new(vt100::Parser::new(nz(rows), nz(cols), 500)));
    let mut reader = pair.master.try_clone_reader().unwrap();
    let mut writer = pair.master.take_writer().unwrap();
    {
        let parser = parser.clone();
        thread::spawn(move || {
            let mut buf = [0u8; 8192];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                parser.lock().unwrap().process(&buf[..n]);
            }
        });
    }

    // --- transcript tail ---
    {
        let (log, shared) = (log.clone(), shared.clone());
        thread::spawn(move || {
            let mut pos = 0u64;
            loop {
                thread::sleep(Duration::from_millis(100));
                let Some(p) = shared.lock().unwrap().transcript.clone() else { continue };
                let Ok(mut f) = File::open(&p) else { continue };
                let mut s = String::new();
                use std::io::Seek;
                f.seek(std::io::SeekFrom::Start(pos)).ok();
                f.read_to_string(&mut s).ok();
                // only consume complete lines
                let Some(last_nl) = s.rfind('\n') else { continue };
                pos += last_nl as u64 + 1;
                for l in s[..last_nl].lines() {
                    let v: Value = serde_json::from_str(l).unwrap_or(json!({}));
                    log.ev("transcript", summarize(&v));
                }
            }
        });
    }

    // --- main loop ---
    let snaps_path = o.out.join("screens.txt");
    let mut snaps = OpenOptions::new().create(true).write(true).truncate(true).open(&snaps_path).unwrap();
    let mut last_screen = String::new();
    let mut trust_done = false;
    let mut typed = false;
    let mut ready_since: Option<Instant> = None;
    let mut stop_seen: Option<Instant> = None;
    let mut injected = false;
    let mut resized = false;
    let mut bash_at: Option<Instant> = None;
    let start = Instant::now();
    loop {
        thread::sleep(Duration::from_millis(200));
        let screen = parser.lock().unwrap().screen().contents();
        if screen != last_screen {
            writeln!(snaps, "===== t={}ms {}x{} =====\n{}", log.t0.elapsed().as_millis(), cols, rows, screen).unwrap();
            last_screen = screen.clone();
        }
        let low = screen.to_lowercase();
        if !trust_done && (low.contains("trust this folder") || low.contains("do you trust")) {
            thread::sleep(Duration::from_millis(500));
            // default choice is "No, exit": arrow down to "Yes, I trust this folder", then Enter
            writer.write_all(b"\x1b[B").unwrap();
            thread::sleep(Duration::from_millis(300));
            writer.write_all(b"\r").unwrap();
            trust_done = true;
            log.ev("driver", json!({"what": "answered trust dialog: Down, Enter"}));
            continue;
        }
        // input box ready: Claude shows a "? for shortcuts" hint or the prompt marker
        if !typed && (low.contains("for shortcuts") || screen.contains('❯') || screen.contains("> ")) {
            let since = *ready_since.get_or_insert(Instant::now());
            if since.elapsed() > Duration::from_millis(1500) {
                writer.write_all(o.prompt.as_bytes()).unwrap();
                thread::sleep(Duration::from_millis(400));
                writer.write_all(b"\r").unwrap();
                typed = true;
                log.ev("driver", json!({"what": "typed prompt + Enter"}));
            }
        }
        if typed && o.resize && !resized && start.elapsed() > Duration::from_secs(4) {
            (rows, cols) = (30, 80);
            pair.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).unwrap();
            parser.lock().unwrap().set_size(nz(rows), nz(cols));
            resized = true;
            log.ev("driver", json!({"what": "resized pty to 80x30"}));
        }
        // tab answers: the person presses a key in the tab (simulated by writing to the pty)
        {
            let shown = low.contains("do you want to") && (low.contains("1. yes") || low.contains("❯ 1"));
            let mut s = shared.lock().unwrap();
            if shown && !s.perm_prompt_shown {
                s.perm_prompt_shown = true;
                drop(s);
                log.ev("driver", json!({"what": "permission dialog visible on screen"}));
            }
        }
        if !injected && shared.lock().unwrap().perm_prompt_shown && (o.approve == "tab-yes" || o.approve == "tab-no" || o.approve == "website-silent") {
            thread::sleep(Duration::from_millis(o.tab_delay_ms));
            let key: &[u8] = if o.approve == "tab-no" { b"\x1b" } else { b"1" };
            writer.write_all(key).unwrap();
            injected = true;
            log.ev("driver", json!({"what": format!("tab keystroke {:?}", String::from_utf8_lossy(key))}));
        }
        {
            let s = shared.lock().unwrap();
            if stop_seen.is_none() && s.events.iter().any(|e| e["hook_event_name"] == "Stop") {
                stop_seen = Some(Instant::now());
            }
            if bash_at.is_none()
                && s.events.iter().any(|e| e["hook_event_name"] == "PostToolUse" || (e["hook_event_name"] == "PreToolUse" && e["tool_name"] == "Bash"))
            {
                bash_at = Some(Instant::now());
            }
        }
        if let (Some(k), Some(b)) = (o.kill_after_bash_s, bash_at) {
            if b.elapsed() > Duration::from_secs(k) {
                break;
            }
        }
        if o.kill_after_bash_s.is_none() {
            if let Some(t) = stop_seen {
                if t.elapsed() > Duration::from_secs(3) {
                    break;
                }
            }
        }
        if start.elapsed() > Duration::from_secs(o.timeout_s) {
            log.ev("driver", json!({"what": "timeout"}));
            break;
        }
        if let Ok(Some(st)) = child.try_wait() {
            log.ev("driver", json!({"what": "child exited", "status": format!("{st:?}")}));
            break;
        }
    }

    // --- stop: kill the process group, check nothing is left ---
    let tree = descendants(pid);
    log.ev("driver", json!({"what": "tree before kill", "procs": tree}));
    // --hard-kill: SIGKILL only (simulates a crash or an impatient stop: claude gets no chance to clean up)
    if !o.hard_kill {
        unsafe {
            libc::killpg(pid, libc::SIGTERM);
        }
        thread::sleep(Duration::from_millis(1500));
    }
    unsafe {
        libc::killpg(pid, libc::SIGKILL);
    }
    let _ = child.wait();
    thread::sleep(Duration::from_millis(500));
    let alive: Vec<_> = tree
        .iter()
        .filter(|p| unsafe { libc::kill(p["pid"].as_i64().unwrap() as i32, 0) } == 0)
        .cloned()
        .collect();
    log.ev("driver", json!({"what": "after killpg", "still_alive": alive}));
    // tool shells run in their own process groups: kill each group seen in the tree
    for p in &alive {
        unsafe {
            libc::killpg(p["pgid"].as_i64().unwrap() as i32, libc::SIGKILL);
        }
    }
    if !alive.is_empty() {
        thread::sleep(Duration::from_millis(300));
        let left: Vec<_> = alive
            .iter()
            .filter(|p| unsafe { libc::kill(p["pid"].as_i64().unwrap() as i32, 0) } == 0)
            .cloned()
            .collect();
        log.ev("driver", json!({"what": "after killing every pgid in the tree", "still_alive": left}));
    }
    // let transcript tail flush
    thread::sleep(Duration::from_millis(300));
    let _ = fs::remove_file(&sock);
}

/// All processes under `root` (by ppid), with pgid, so we can see who left the group.
fn descendants(root: i32) -> Vec<Value> {
    let out = std::process::Command::new("ps").args(["-A", "-o", "pid=,ppid=,pgid=,comm="]).output().unwrap();
    let txt = String::from_utf8_lossy(&out.stdout);
    let mut kids: HashMap<i32, Vec<(i32, i32, String)>> = HashMap::new();
    for l in txt.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 4 {
            continue;
        }
        let (p, pp, pg) = (f[0].parse().unwrap_or(0), f[1].parse().unwrap_or(0), f[2].parse().unwrap_or(0));
        kids.entry(pp).or_default().push((p, pg, f[3..].join(" ")));
    }
    let mut res = vec![json!({"pid": root, "pgid": root, "comm": "claude"})];
    let mut stack = vec![root];
    while let Some(p) = stack.pop() {
        for (c, pg, comm) in kids.get(&p).cloned().unwrap_or_default() {
            res.push(json!({"pid": c, "ppid": p, "pgid": pg, "comm": comm}));
            stack.push(c);
        }
    }
    res
}

/// Short form of one transcript line: type, timestamp, tool names, ids.
fn summarize(v: &Value) -> Value {
    let mut s = json!({
        "what": format!("transcript:{}", v["type"].as_str().unwrap_or("?")),
        "type": v["type"], "subtype": v["subtype"], "timestamp": v["timestamp"],
        "uuid": v["uuid"], "isSidechain": v["isSidechain"], "agentId": v["agentId"],
        "keys": v.as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()),
    });
    if let Some(c) = v["message"]["content"].as_array() {
        let parts: Vec<Value> = c
            .iter()
            .map(|p| {
                json!({"type": p["type"], "name": p["name"], "id": p["id"], "tool_use_id": p["tool_use_id"],
                       "is_error": p["is_error"],
                       "text": p["text"].as_str().or(p["content"].as_str()).map(|t| t.chars().take(160).collect::<String>())})
            })
            .collect();
        s["content"] = json!(parts);
    } else if let Some(t) = v["message"]["content"].as_str() {
        s["text"] = json!(t.chars().take(160).collect::<String>());
    }
    s
}

fn nz(x: u16) -> std::num::NonZeroU16 {
    std::num::NonZeroU16::new(x).unwrap()
}
