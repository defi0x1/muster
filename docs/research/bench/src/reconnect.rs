use crate::net::*;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::{mpsc, Notify};
use tokio::task::{JoinHandle, JoinSet};

type State = Arc<Mutex<HashMap<u32, u64>>>;

fn bind(addr: SocketAddr) -> TcpListener {
    let s = TcpSocket::new_v4().unwrap(); s.set_reuseaddr(true).unwrap(); s.bind(addr).unwrap(); s.listen(2048).unwrap()
}
/// Broker: hello(id) then msg(seq) -> records seq, replies ack(seq). Aborting the handle drops all sockets.
fn start_broker(addr: SocketAddr, state: State) -> JoinHandle<()> {
    let l = bind(addr);
    tokio::spawn(async move {
        let mut set = JoinSet::new();
        loop {
            let (s, _) = l.accept().await.unwrap();
            s.set_nodelay(true).unwrap();
            let st = state.clone();
            set.spawn(async move {
                let (r, mut w) = s.into_split();
                let mut rd = BufReader::new(r); let mut buf = vec![];
                let mut id = 0;
                while read_frame(&mut rd, &mut buf).await.is_ok() {
                    match buf[4] {
                        2 => id = fdst(&buf),
                        1 => { let seq = get_ts(&buf); { let mut g = st.lock().unwrap(); let e = g.entry(id).or_insert(0); *e = (*e).max(seq); }
                               let mut a = make_frame(6, 0, HDR); set_ts(&mut a, seq); if w.write_all(&a).await.is_err() { break; } }
                        _ => {}
                    }
                }
            });
        }
    })
}

#[derive(Clone, Copy)]
struct Backoff { base: f64, cap: f64, immediate_first: bool }
fn delay(b: Backoff, attempt: u32, rng: &mut Rng) -> Duration {
    if attempt == 0 && b.immediate_first { return Duration::ZERO; }
    let top = (b.base * 2f64.powi(attempt as i32)).min(b.cap);
    Duration::from_secs_f64(rng.f64() * top) // full jitter
}

/// Worker: keeps one tunnel; on drop re-dials with backoff, re-sends hello and replays its unacked message (seq 1), resumed == ack received.
async fn worker(id: u32, addr: SocketAddr, kill: Arc<Notify>, resumed: mpsc::UnboundedSender<(u32, Instant)>, b: Backoff) {
    let mut rng = Rng::new(id as u64 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64);
    let mut attempt = 0u32;
    loop {
        if let Ok(s) = TcpStream::connect(addr).await {
            s.set_nodelay(true).ok();
            let (r, mut w) = s.into_split();
            let mut rd = BufReader::new(r); let mut buf = vec![];
            let mut f = make_frame(2, id, HDR); let _ = w.write_all(&f).await;
            f = make_frame(1, 0, 200); set_ts(&mut f, 1); // replay unacked seq 1
            let _ = w.write_all(&f).await;
            if read_frame(&mut rd, &mut buf).await.is_ok() && buf[4] == 6 {
                attempt = 0;
                let _ = resumed.send((id, Instant::now()));
                tokio::select! { _ = kill.notified() => {}, _ = async { while read_frame(&mut rd, &mut buf).await.is_ok() {} } => {} }
                // socket dropped here
            }
        }
        tokio::time::sleep(delay(b, attempt, &mut rng)).await;
        attempt += 1;
    }
}

fn pct(v: &mut Vec<f64>, q: f64) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[((v.len() - 1) as f64 * q).round() as usize] }

pub async fn claim6() {
    println!("## CLAIM 6: reconnect mechanics (loopback TCP, in-process broker, hello + replay of 1 unacked msg, resumed = ack received)");
    let addr: SocketAddr = "127.0.0.1:19443".parse().unwrap();

    // A: socket killed, broker stays up. 3 sets x 30 trials.
    for (name, b) in [("full-jitter base=500ms cap=30s", Backoff { base: 0.5, cap: 30.0, immediate_first: false }),
                      ("immediate first retry, then jitter", Backoff { base: 0.5, cap: 30.0, immediate_first: true })] {
        let (mut p50, mut p99, mut mn, mut mx) = (vec![], vec![], vec![], vec![]);
        for _ in 0..3 {
            let st: State = Arc::new(Mutex::new(HashMap::new()));
            let br = start_broker(addr, st);
            let kill = Arc::new(Notify::new());
            let (tx, mut rx) = mpsc::unbounded_channel();
            let w = tokio::spawn(worker(1, addr, kill.clone(), tx, b));
            rx.recv().await.unwrap();
            let mut ts = vec![];
            for _ in 0..30 {
                tokio::time::sleep(Duration::from_millis(50)).await;
                let t = Instant::now(); kill.notify_one();
                let (_, t2) = rx.recv().await.unwrap();
                ts.push(t2.duration_since(t).as_secs_f64() * 1000.0);
            }
            mn.push(ts.iter().cloned().fold(1e9, f64::min)); mx.push(ts.iter().cloned().fold(0.0, f64::max));
            p50.push(pct(&mut ts, 0.5)); p99.push(pct(&mut ts, 0.99));
            w.abort(); br.abort();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        println!("A socket-kill, broker up, {:<36} resume_ms p50={} p99={} min={} max={}", name, mmm(&p50), mmm(&p99), mmm(&mn), mmm(&mx));
    }

    // B: broker killed, down 3 s, restarted; time measured from broker restart (and from kill).
    {
        let b = Backoff { base: 0.5, cap: 30.0, immediate_first: false };
        let (mut after_up, mut after_kill) = (vec![], vec![]);
        for _ in 0..15 {
            let st: State = Arc::new(Mutex::new(HashMap::new()));
            let br = start_broker(addr, st.clone());
            let kill = Arc::new(Notify::new());
            let (tx, mut rx) = mpsc::unbounded_channel();
            let w = tokio::spawn(worker(1, addr, kill, tx, b));
            rx.recv().await.unwrap();
            let t_kill = Instant::now();
            br.abort(); let _ = br.await;
            tokio::time::sleep(Duration::from_secs(3)).await;
            let t_up = Instant::now();
            let br2 = start_broker(addr, st);
            let (_, t2) = rx.recv().await.unwrap();
            after_up.push(t2.duration_since(t_up).as_secs_f64() * 1000.0);
            after_kill.push(t2.duration_since(t_kill).as_secs_f64() * 1000.0);
            w.abort(); br2.abort(); let _ = br2.await;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        println!("B broker down 3.0 s, base=500ms cap=30s, 15 trials: ms after broker back: p50={:.0} p90={:.0} max={:.0} min={:.0}  | ms after kill: p50={:.0} max={:.0}",
            pct(&mut after_up.clone(), 0.5), pct(&mut after_up.clone(), 0.9), pct(&mut after_up.clone(), 1.0), pct(&mut after_up.clone(), 0.0), pct(&mut after_kill.clone(), 0.5), pct(&mut after_kill, 1.0));
    }

    // B2: cap behaviour, time-scaled 1/10 (base=50ms cap=3s) outage 8 s: ms after broker back must be <= ~3000
    {
        let b = Backoff { base: 0.05, cap: 3.0, immediate_first: false };
        let mut v = vec![];
        for _ in 0..4 {
            let st: State = Arc::new(Mutex::new(HashMap::new()));
            let br = start_broker(addr, st.clone());
            let (tx, mut rx) = mpsc::unbounded_channel();
            let w = tokio::spawn(worker(1, addr, Arc::new(Notify::new()), tx, b));
            rx.recv().await.unwrap();
            br.abort(); let _ = br.await;
            tokio::time::sleep(Duration::from_secs(8)).await;
            let t_up = Instant::now();
            let br2 = start_broker(addr, st);
            let (_, t2) = rx.recv().await.unwrap();
            v.push(t2.duration_since(t_up).as_secs_f64() * 1000.0);
            w.abort(); br2.abort(); let _ = br2.await;
        }
        println!("B2 (time-scaled 1/10: base=50ms cap=3s) 8 s outage, ms after broker back: {:?}", v.iter().map(|x| x.round()).collect::<Vec<_>>());
    }

    // C: herd. 1000 workers, broker restart after 2 s down.
    {
        let b = Backoff { base: 0.5, cap: 30.0, immediate_first: false };
        for _ in 0..3 {
            let st: State = Arc::new(Mutex::new(HashMap::new()));
            let br = start_broker(addr, st.clone());
            let (tx, mut rx) = mpsc::unbounded_channel();
            let mut ws = vec![];
            for id in 1..=1000u32 { ws.push(tokio::spawn(worker(id, addr, Arc::new(Notify::new()), tx.clone(), b))); }
            for _ in 0..1000 { rx.recv().await.unwrap(); }
            br.abort(); let _ = br.await;
            tokio::time::sleep(Duration::from_secs(2)).await;
            let t_up = Instant::now();
            let br2 = start_broker(addr, st);
            let mut v = vec![];
            for _ in 0..1000 { let (_, t) = rx.recv().await.unwrap(); v.push(t.duration_since(t_up).as_secs_f64() * 1000.0); }
            println!("C herd 1000 workers, 2 s outage: ms after broker back p50={:.0} p99={:.0} last={:.0}", pct(&mut v, 0.5), pct(&mut v, 0.99), pct(&mut v, 1.0));
            for w in ws { w.abort(); } br2.abort(); let _ = br2.await;
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}
