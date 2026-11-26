use crate::net::*;
use futures_util::{SinkExt, StreamExt};
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{tcp::OwnedWriteHalf, TcpListener, TcpSocket, TcpStream, UdpSocket};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

const PING_BODY: usize = 64;
const BULK: usize = 100 * 1024 * 1024;
const FIFO_CAP: usize = 16;

pub struct Hol { rec: AtomicBool, finished: AtomicBool, hist: Mutex<Hist> }
fn on_reply(h: &Hol, f: &[u8]) {
    match f[4] {
        3 => if h.rec.load(Relaxed) { h.hist.lock().unwrap().record(now_ns().saturating_sub(get_ts(f)).max(1)).unwrap(); },
        5 => h.finished.store(true, Relaxed),
        _ => {}
    }
}

#[derive(Clone)]
pub enum Out { Fifo(mpsc::Sender<Vec<u8>>), Prio { hi: mpsc::Sender<Vec<u8>>, lo: mpsc::Sender<Vec<u8>> } }
impl Out {
    async fn ping(&self, f: Vec<u8>) { let _ = match self { Out::Fifo(t) => t.send(f).await, Out::Prio { hi, .. } => hi.send(f).await }; }
    async fn bulk(&self, f: Vec<u8>) { let _ = match self { Out::Fifo(t) => t.send(f).await, Out::Prio { lo, .. } => lo.send(f).await }; }
}
trait FrameSink { fn put(&mut self, f: Vec<u8>) -> impl Future<Output = io::Result<()>> + Send; }
impl FrameSink for OwnedWriteHalf { async fn put(&mut self, f: Vec<u8>) -> io::Result<()> { self.write_all(&f).await } }
type WsSink = futures_util::stream::SplitSink<tokio_tungstenite::WebSocketStream<TcpStream>, Message>;
impl FrameSink for WsSink { async fn put(&mut self, f: Vec<u8>) -> io::Result<()> { self.send(Message::Binary(f.into())).await.map_err(io::Error::other) } }

fn spawn_writer<S: FrameSink + Send + 'static>(mut sink: S, prio: bool) -> Out {
    if !prio {
        let (tx, mut rx) = mpsc::channel::<Vec<u8>>(FIFO_CAP);
        tokio::spawn(async move { while let Some(f) = rx.recv().await { if sink.put(f).await.is_err() { break; } } });
        Out::Fifo(tx)
    } else {
        let (hi_tx, mut hi) = mpsc::channel::<Vec<u8>>(FIFO_CAP);
        let (lo_tx, mut lo) = mpsc::channel::<Vec<u8>>(2);
        tokio::spawn(async move {
            loop {
                let f = match hi.try_recv() {
                    Ok(f) => f,
                    Err(_) => tokio::select! { biased; Some(f) = hi.recv() => f, Some(f) = lo.recv() => f, else => break },
                };
                if sink.put(f).await.is_err() { break; }
            }
        });
        Out::Prio { hi: hi_tx, lo: lo_tx }
    }
}

struct Srv { total: usize, got: usize }
impl Srv {
    fn on(&mut self, f: &[u8]) -> Option<Vec<u8>> {
        match f[4] {
            0 => { let mut r = f.to_vec(); r[4] = 3; Some(r) }
            4 => { self.got += f.len() - 4; if self.got >= self.total { Some(make_frame(5, 0, HDR)) } else { None } }
            _ => None,
        }
    }
}

fn setbuf(s: &TcpSocket, buf: Option<usize>) { if let Some(b) = buf { s.set_send_buffer_size(b as u32).unwrap(); s.set_recv_buffer_size(b as u32).unwrap(); } }
fn listener(buf: Option<usize>) -> TcpListener {
    let s = TcpSocket::new_v4().unwrap(); s.set_reuseaddr(true).unwrap(); setbuf(&s, buf);
    s.bind("127.0.0.1:0".parse().unwrap()).unwrap(); s.listen(16).unwrap()
}
async fn connect(addr: SocketAddr, buf: Option<usize>) -> TcpStream {
    let s = TcpSocket::new_v4().unwrap(); setbuf(&s, buf);
    let c = s.connect(addr).await.unwrap(); c.set_nodelay(true).unwrap(); c
}

async fn pump(mut r: tokio::net::tcp::OwnedReadHalf, mut w: OwnedWriteHalf, rate: f64) {
    let mut buf = [0u8; 4096];
    let mut next = Instant::now();
    loop {
        let n = match r.read(&mut buf).await { Ok(0) | Err(_) => break, Ok(n) => n };
        let now = Instant::now();
        if next + Duration::from_millis(5) < now { next = now - Duration::from_millis(5); } // bounded catch-up so timer overshoot does not lose rate
        next += Duration::from_secs_f64(n as f64 / rate);
        if next > now + Duration::from_micros(500) { tokio::time::sleep_until(next.into()).await; }
        if w.write_all(&buf[..n]).await.is_err() { break; }
    }
}
async fn tcp_shaper(l: TcpListener, target: SocketAddr, rate: f64, buf: Option<usize>) {
    let (c, _) = l.accept().await.unwrap(); c.set_nodelay(true).unwrap();
    let s = connect(target, buf).await;
    let (cr, cw) = c.into_split(); let (sr, sw) = s.into_split();
    tokio::join!(pump(cr, sw, rate), pump(sr, cw, rate));
}

/// Rate-limited UDP forwarder with a drop-tail queue (bytes).
async fn udp_forward(sock: Arc<UdpSocket>, dest: Arc<Mutex<Option<SocketAddr>>>, mut rx: mpsc::UnboundedReceiver<Vec<u8>>, depth: Arc<AtomicUsize>, rate: f64) {
    let mut next = Instant::now();
    while let Some(p) = rx.recv().await {
        let now = Instant::now();
        if next + Duration::from_millis(5) < now { next = now - Duration::from_millis(5); } // bounded catch-up so timer overshoot does not lose rate
        next += Duration::from_secs_f64(p.len() as f64 / rate);
        if next > now + Duration::from_micros(500) { tokio::time::sleep_until(next.into()).await; }
        depth.fetch_sub(p.len(), Relaxed);
        let d = *dest.lock().unwrap();
        if let Some(d) = d { let _ = sock.send_to(&p, d).await; }
    }
}
async fn udp_shaper(front: UdpSocket, server: SocketAddr, rate: f64, qlimit: usize) {
    let front = Arc::new(front);
    let back = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let client: Arc<Mutex<Option<SocketAddr>>> = Arc::new(Mutex::new(None));
    let srv: Arc<Mutex<Option<SocketAddr>>> = Arc::new(Mutex::new(Some(server)));
    let (utx, urx) = mpsc::unbounded_channel(); let (dtx, drx) = mpsc::unbounded_channel();
    let (ud, dd) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    tokio::spawn(udp_forward(back.clone(), srv, urx, ud.clone(), rate));
    tokio::spawn(udp_forward(front.clone(), client.clone(), drx, dd.clone(), rate));
    let (f2, b2, c2) = (front.clone(), back.clone(), client.clone());
    tokio::spawn(async move {
        let mut buf = vec![0u8; 65536];
        loop {
            let Ok((n, from)) = f2.recv_from(&mut buf).await else { break };
            *c2.lock().unwrap() = Some(from);
            if ud.load(Relaxed) + n <= qlimit { ud.fetch_add(n, Relaxed); let _ = utx.send(buf[..n].to_vec()); }
        }
        drop(b2);
    });
    let mut buf = vec![0u8; 65536];
    loop {
        let Ok((n, _)) = back.recv_from(&mut buf).await else { break };
        if dd.load(Relaxed) + n <= qlimit { dd.fetch_add(n, Relaxed); let _ = dtx.send(buf[..n].to_vec()); }
    }
}

async fn drive(out: Out, hol: Arc<Hol>, bulk_total: usize, chunk: usize, alone_secs: u64) -> f64 {
    hol.rec.store(true, Relaxed);
    let t0 = Instant::now();
    if bulk_total > 0 {
        let o = out.clone();
        tokio::spawn(async move { for _ in 0..bulk_total / chunk { o.bulk(make_frame(4, 0, chunk)).await; } });
    }
    loop {
        if bulk_total > 0 && hol.finished.load(Relaxed) { break; }
        if bulk_total == 0 && t0.elapsed() >= Duration::from_secs(alone_secs) { break; }
        let mut f = make_frame(0, 0, PING_BODY);
        set_ts(&mut f, now_ns());
        let o = out.clone();
        tokio::spawn(async move { o.ping(f).await });
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    hol.rec.store(false, Relaxed);
    t0.elapsed().as_secs_f64()
}
fn new_hol() -> Arc<Hol> { Arc::new(Hol { rec: AtomicBool::new(false), finished: AtomicBool::new(false), hist: Mutex::new(hist()) }) }

pub struct Cfg { pub bulk: bool, pub chunk: usize, pub prio: bool, pub rate_mbit: f64, pub buf: Option<usize> }

async fn run_tcp(c: &Cfg, ws: bool) -> (St, f64) {
    let total = if c.bulk { BULK } else { 0 };
    let sl = listener(c.buf);
    let saddr = sl.local_addr().unwrap();
    tokio::spawn(async move {
        let (s, _) = sl.accept().await.unwrap(); s.set_nodelay(true).unwrap();
        let mut st = Srv { total, got: 0 };
        if !ws {
            let (r, mut w) = s.into_split();
            let mut rd = BufReader::with_capacity(65536, r); let mut buf = vec![];
            while read_frame(&mut rd, &mut buf).await.is_ok() { if let Some(rep) = st.on(&buf) { let _ = w.write_all(&rep).await; } }
        } else {
            let (mut sink, mut stream) = tokio_tungstenite::accept_async(s).await.unwrap().split();
            while let Some(Ok(m)) = stream.next().await {
                if let Message::Binary(b) = m { if let Some(rep) = st.on(&b) { let _ = sink.send(Message::Binary(rep.into())).await; } }
            }
        }
    });
    let target = if c.rate_mbit > 0.0 {
        let fl = listener(c.buf); let a = fl.local_addr().unwrap();
        tokio::spawn(tcp_shaper(fl, saddr, c.rate_mbit * 1e6 / 8.0, c.buf)); a
    } else { saddr };
    let hol = new_hol();
    let s = connect(target, c.buf).await;
    let out;
    if !ws {
        let (r, w) = s.into_split();
        let h = hol.clone();
        tokio::spawn(async move { let mut rd = BufReader::new(r); let mut buf = vec![]; while read_frame(&mut rd, &mut buf).await.is_ok() { on_reply(&h, &buf); } });
        out = spawn_writer(w, c.prio);
    } else {
        let (sink, mut stream) = tokio_tungstenite::client_async("ws://127.0.0.1/", s).await.unwrap().0.split();
        let h = hol.clone();
        tokio::spawn(async move { while let Some(Ok(m)) = stream.next().await { if let Message::Binary(b) = m { on_reply(&h, &b); } } });
        out = spawn_writer(sink, c.prio);
    }
    let secs = drive(out, hol.clone(), total, c.chunk, 10).await;
    let s = st(&hol.hist.lock().unwrap());
    (s, if c.bulk { BULK as f64 / 1e6 / secs } else { 0.0 })
}

async fn run_quic(c: &Cfg) -> (St, f64) {
    let total = if c.bulk { BULK } else { 0 };
    let (scfg, cert) = quic_server_cfg();
    let sep = quinn::Endpoint::server(scfg, "127.0.0.1:0".parse().unwrap()).unwrap();
    let saddr = sep.local_addr().unwrap();
    let srv = tokio::spawn(async move {
        let conn = sep.accept().await.unwrap().await.unwrap();
        let c2 = conn.clone();
        tokio::spawn(async move {
            let (mut s, r) = c2.accept_bi().await.unwrap();
            let mut rd = BufReader::new(r); let mut buf = vec![];
            while read_frame(&mut rd, &mut buf).await.is_ok() { if buf[4] == 0 { buf[4] = 3; let _ = s.write_all(&buf).await; } }
        });
        if total > 0 {
            let mut r = conn.accept_uni().await.unwrap();
            let mut b = vec![0u8; 65536]; let mut got = 0;
            while let Some(n) = r.read(&mut b).await.unwrap() { got += n; }
            assert_eq!(got, total);
            let mut d = conn.open_uni().await.unwrap();
            d.write_all(&[1]).await.unwrap(); d.finish().unwrap();
        }
        conn.closed().await;
    });
    let target = if c.rate_mbit > 0.0 {
        let front = UdpSocket::bind("127.0.0.1:0").await.unwrap(); let a = front.local_addr().unwrap();
        tokio::spawn(udp_shaper(front, saddr, c.rate_mbit * 1e6 / 8.0, 128 * 1024)); a
    } else { saddr };
    let cep = quic_client_endpoint(&cert);
    let conn = cep.connect(target, "localhost").unwrap().await.unwrap();
    let hol = new_hol();
    let (mut ps, pr) = conn.open_bi().await.unwrap();
    ps.set_priority(if c.prio { 10 } else { 0 }).unwrap();
    { let h = hol.clone(); tokio::spawn(async move { let mut rd = BufReader::new(pr); let mut buf = vec![]; while read_frame(&mut rd, &mut buf).await.is_ok() { on_reply(&h, &buf); } }); }
    let t0 = Instant::now();
    if c.bulk {
        let mut bs = conn.open_uni().await.unwrap();
        bs.set_priority(0).unwrap();
        let chunk = vec![7u8; c.chunk]; let n = total / c.chunk;
        tokio::spawn(async move { for _ in 0..n { bs.write_all(&chunk).await.unwrap(); } bs.finish().unwrap(); let _ = bs.stopped().await; });
        let (h, c2) = (hol.clone(), conn.clone());
        tokio::spawn(async move { let mut d = c2.accept_uni().await.unwrap(); let mut b = [0u8; 1]; let _ = d.read_exact(&mut b).await; h.finished.store(true, Relaxed); });
    }
    hol.rec.store(true, Relaxed);
    loop {
        if c.bulk && hol.finished.load(Relaxed) { break; }
        if !c.bulk && t0.elapsed() >= Duration::from_secs(10) { break; }
        let mut f = make_frame(0, 0, PING_BODY); set_ts(&mut f, now_ns());
        ps.write_all(&f).await.unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    hol.rec.store(false, Relaxed);
    let secs = t0.elapsed().as_secs_f64();
    conn.close(0u32.into(), b"done");
    srv.abort();
    let s = st(&hol.hist.lock().unwrap());
    (s, if c.bulk { BULK as f64 / 1e6 / secs } else { 0.0 })
}

pub async fn claim4(only: Option<&str>) {
    println!("## CLAIM 4: head-of-line blocking. interactive 64 B ping every 5 ms (RTT incl. queue wait) while 100 MiB bulk shares the connection");
    println!("bottleneck: userland shaper between client and server (rate shown); 'direct' = plain loopback no shaper. bulk goes client->server, same direction as pings.");
    let rates = [50.0f64, 0.0];
    let kb = 1024;
    // (name, transport, cfg builder)
    let variants: Vec<(&str, &str, bool, usize, bool, Option<usize>)> = vec![
        // name, transport, bulk, chunk, prio, sockbuf
        ("tcp-alone", "tcp", false, 16 * kb, false, None),
        ("tcp-fifo-16k", "tcp", true, 16 * kb, false, None),
        ("tcp-fifo-64k", "tcp", true, 64 * kb, false, None),
        ("tcp-prio-16k", "tcp", true, 16 * kb, true, None),
        ("tcp-prio-16k-smallbuf", "tcp", true, 16 * kb, true, Some(16 * kb)),
        ("ws-alone", "ws", false, 16 * kb, false, None),
        ("ws-fifo-16k", "ws", true, 16 * kb, false, None),
        ("ws-prio-16k", "ws", true, 16 * kb, true, None),
        ("quic-alone", "quic", false, 16 * kb, false, None),
        ("quic-equalprio", "quic", true, 16 * kb, false, None),
        ("quic-prio", "quic", true, 16 * kb, true, None),
    ];
    for rate in rates {
        for (name, tr, bulk, chunk, prio, buf) in &variants {
            if let Some(o) = only { if !name.contains(o) { continue; } }
            if rate == 0.0 && name.contains("small") { continue; }
            let cfg = Cfg { bulk: *bulk, chunk: *chunk, prio: *prio, rate_mbit: rate, buf: *buf };
            let (mut p50, mut p99, mut p999, mut mx, mut tp, mut ns) = (vec![], vec![], vec![], vec![], vec![], vec![]);
            let reps = if !*bulk { 2 } else { 3 };
            for _ in 0..reps {
                let (s, mbs) = match *tr { "quic" => run_quic(&cfg).await, "ws" => run_tcp(&cfg, true).await, _ => run_tcp(&cfg, false).await };
                p50.push(s.p50 / 1000.0); p99.push(s.p99 / 1000.0); p999.push(s.p999 / 1000.0); mx.push(s.max / 1000.0); tp.push(mbs); ns.push(s.n as f64);
            }
            println!("link={} {:<24} rtt_ms p50={} p99={} p99.9={} max={} | bulk MB/s={} | samples~{:.0}",
                if rate > 0.0 { format!("{}Mbit", rate) } else { "direct".into() }, name, mmm(&p50), mmm(&p99), mmm(&p999), mmm(&mx), mmm(&tp), ns[0]);
        }
    }
}
