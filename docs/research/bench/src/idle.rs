use crate::broker::*;
use crate::net::*;
use std::io::{BufRead, BufReader as StdBufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

const BUFCAP: usize = 8192;
const CERT: &str = "/private/tmp/claude-501/-Users-0x1-Documents-agentics/cd9addf4-1c1b-499f-a66f-29784de46533/scratchpad/bench/results/cert.der";

pub async fn broker_proc(kind: Kind, port: u16, audit: bool) {
    let a = if audit { Some(Audit::new("/tmp/muster-bench-idle-audit.log", HashKind::Sha256, false)) } else { None };
    let broker = Broker::new(2000, a);
    match kind {
        Kind::Tcp => {
            let l = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
            println!("LISTENING");
            loop {
                let (s, _) = l.accept().await.unwrap();
                let io = tcp_io(s);
                let b = broker.clone();
                tokio::spawn(async move { b.handle(io.rd, io.wr, BUFCAP).await });
            }
        }
        Kind::Quic => {
            let (sc, cert) = quic_server_cfg();
            std::fs::write(CERT, cert).unwrap();
            let ep = quinn::Endpoint::server(sc, ([127, 0, 0, 1], port).into()).unwrap();
            println!("LISTENING");
            while let Some(inc) = ep.accept().await {
                let b = broker.clone();
                tokio::spawn(async move {
                    let Ok(conn) = inc.await else { return };
                    let Ok((s, r)) = conn.accept_bi().await else { return };
                    b.handle(Box::new(r), Box::new(s), BUFCAP).await;
                    drop(conn);
                });
            }
        }
    }
}

type W = Arc<tokio::sync::Mutex<Wr>>;
pub async fn clients_proc(kind: Kind, port: u16, n: u32, idle_s: u64, load_s: u64, rate: u64) {
    let lat = Arc::new(Mutex::new(hist()));
    let recvd = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let mut writers: Vec<W> = vec![];
    let cert = if kind == Kind::Quic { Some(std::fs::read(CERT).unwrap()) } else { None };
    let qep = cert.as_ref().map(|c| quic_client_endpoint(c));
    let mut keeps: Vec<Box<dyn std::any::Any + Send>> = vec![];
    for batch in (1..=n).collect::<Vec<_>>().chunks(50) {
        let mut hs = vec![];
        for &id in batch {
            let qep = qep.clone();
            hs.push(tokio::spawn(async move {
                let (io, keep): (Io, Box<dyn std::any::Any + Send>) = match kind {
                    Kind::Tcp => {
                        let s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                        (tcp_io(s), Box::new(()))
                    }
                    Kind::Quic => {
                        let conn = qep.unwrap().connect(([127, 0, 0, 1], port).into(), "localhost").unwrap().await.unwrap();
                        let (s, r) = conn.open_bi().await.unwrap();
                        (Io { rd: Box::new(r), wr: Box::new(s), keep: Box::new(()) }, Box::new(conn))
                    }
                };
                (id, io, keep)
            }));
        }
        for h in hs {
            let (id, io, keep) = h.await.unwrap();
            keeps.push(keep);
            let w: W = Arc::new(tokio::sync::Mutex::new(io.wr));
            w.lock().await.write_all(&make_frame(2, id, HDR)).await.unwrap();
            writers.push(w.clone());
            let (lat, recvd) = (lat.clone(), recvd.clone());
            let mut rd = BufReader::with_capacity(BUFCAP, io.rd);
            tokio::spawn(async move {
                let mut buf = Vec::new();
                while read_frame(&mut rd, &mut buf).await.is_ok() {
                    if buf[4] == 1 {
                        lat.lock().unwrap().record(now_ns().saturating_sub(get_ts(&buf)).max(1)).unwrap();
                        recvd.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            });
            // heartbeat: ping every 15 s, random phase
            let w2 = w.clone();
            let mut rng = Rng::new(id as u64);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs_f64(rng.f64() * 15.0)).await;
                let mut f = make_frame(0, 0, HDR);
                loop {
                    set_ts(&mut f, now_ns());
                    if w2.lock().await.write_all(&f).await.is_err() { break; }
                    tokio::time::sleep(Duration::from_secs(15)).await;
                }
            });
        }
    }
    tokio::time::sleep(Duration::from_secs(3)).await;
    println!("READY");
    tokio::time::sleep(Duration::from_secs(idle_s)).await;
    println!("LOADSTART");
    let mut sent = 0u64;
    let mut tick = tokio::time::interval(Duration::from_micros(1_000_000 / rate.max(1)));
    let end = Instant::now() + Duration::from_secs(load_s);
    let mut f = make_frame(1, 0, 200);
    while Instant::now() < end {
        tick.tick().await;
        let i = (sent % n as u64) as u32;
        let dst = (i + 1) % n + 1;
        f[5..9].copy_from_slice(&dst.to_be_bytes());
        set_ts(&mut f, now_ns());
        writers[i as usize].lock().await.write_all(&f).await.unwrap();
        sent += 1;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let s = st(&lat.lock().unwrap());
    println!("DONE sent={} recvd={} e2e_p50_us={:.0} e2e_p99_us={:.0}", sent, recvd.load(std::sync::atomic::Ordering::Relaxed), s.p50, s.p99);
    drop(keeps);
}

fn ps(pid: u32) -> (f64, f64) {
    let o = Command::new("ps").args(["-o", "rss=,time=", "-p", &pid.to_string()]).output().unwrap();
    let s = String::from_utf8_lossy(&o.stdout);
    let mut it = s.split_whitespace();
    let rss: f64 = it.next().unwrap().parse().unwrap();
    let cpu = it.next().unwrap().split(':').fold(0.0, |a, p| a * 60.0 + p.parse::<f64>().unwrap());
    (rss / 1024.0, cpu)
}

/// Driver: broker and clients run as two separate OS processes.
pub fn driver(kind: &str, n: u32, idle_s: u64, load_s: u64, rate: u64, audit: bool, port: u16) {
    let exe = std::env::current_exe().unwrap();
    let mut b = Command::new(&exe).args(["broker", kind, &port.to_string(), if audit { "1" } else { "0" }]).stdout(Stdio::piped()).spawn().unwrap();
    let mut bl = StdBufReader::new(b.stdout.take().unwrap());
    let mut line = String::new();
    bl.read_line(&mut line).unwrap();
    assert!(line.starts_with("LISTENING"));
    std::thread::sleep(Duration::from_secs(1));
    let pid = b.id();
    let (rss0, cpu0) = ps(pid);
    let mut c = Command::new(&exe).args(["clients", kind, &port.to_string(), &n.to_string(), &idle_s.to_string(), &load_s.to_string(), &rate.to_string()]).stdout(Stdio::piped()).spawn().unwrap();
    let cl = StdBufReader::new(c.stdout.take().unwrap());
    let (mut ready, mut ls) = ((0.0, 0.0, Instant::now()), (0.0, 0.0, Instant::now()));
    for l in cl.lines() {
        let l = l.unwrap();
        let (r, cpu) = ps(pid);
        if l.starts_with("READY") { ready = (r, cpu, Instant::now()); }
        else if l.starts_with("LOADSTART") { ls = (r, cpu, Instant::now()); }
        else if l.starts_with("DONE") {
            let idle_cpu = (ls.1 - ready.1) / ls.2.duration_since(ready.2).as_secs_f64() * 100.0;
            // load window ends ~ load_s + 0.5 s after LOADSTART
            let load_wall = ls.2.elapsed().as_secs_f64();
            let load_cpu = (cpu - ls.1) / load_wall * 100.0;
            println!("{} n={} audit={} | rss_empty={:.1}MB rss_connected={:.1}MB -> {:.1} KB/conn | rss_after_load={:.1}MB | idle_cpu={:.2}% of 1 core (hb 15s, {} pings/s) | load_cpu@{}msg/s={:.2}% | {}",
                kind, n, audit, rss0, ls.0, (ls.0 - rss0) * 1024.0 / n as f64, r, idle_cpu, n as f64 / 15.0, rate, load_cpu, l);
        }
    }
    let _ = c.wait();
    let _ = b.kill();
    let _ = b.wait();
    let _ = cpu0;
}
