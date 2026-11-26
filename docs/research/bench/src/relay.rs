use crate::broker::*;
use crate::net::*;
use std::time::{Duration, Instant};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

#[derive(Clone, Copy, Debug)]
pub enum Mode { Direct, Relay(Option<(HashKind, bool)>) }
impl Mode {
    fn name(&self) -> String {
        match self {
            Mode::Direct => "direct".into(),
            Mode::Relay(None) => "relay(policy only)".into(),
            Mode::Relay(Some((k, f))) => format!("relay(policy+audit {:?}{})", k, if *f { "+fsync" } else { "" }),
        }
    }
}

/// Set up sender writer + receiver reader either directly or through a broker.
async fn setup(kind: Kind, mode: Mode) -> (Wr, Rd, Vec<Box<dyn std::any::Any + Send>>) {
    let mut hold: Vec<Box<dyn std::any::Any + Send>> = vec![];
    match mode {
        Mode::Direct => {
            let (a, b) = pair(kind).await;
            hold.push(Box::new((a.rd, a.keep, b.wr, b.keep)));
            (a.wr, b.rd, hold)
        }
        Mode::Relay(cfg) => {
            let audit = cfg.map(|(k, f)| Audit::new("/tmp/muster-bench-audit.log", k, f));
            let broker = Broker::new(4, audit);
            let (a, a_srv) = pair(kind).await;
            let (b, b_srv) = pair(kind).await;
            for srv in [a_srv, b_srv] {
                let br = broker.clone();
                tokio::spawn(async move { let k = srv.keep; br.handle(srv.rd, srv.wr, 65536).await; drop(k); });
            }
            let mut aw = a.wr;
            let mut bw = b.wr;
            let mut h = make_frame(2, 1, HDR); aw.write_all(&h).await.unwrap();
            h = make_frame(2, 2, HDR); bw.write_all(&h).await.unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
            hold.push(Box::new((a.rd, a.keep, bw, b.keep)));
            (aw, b.rd, hold)
        }
    }
}

/// Closed-loop one-way latency: A sends one message, waits until B received it, optional gap, repeat.
pub async fn one_way(kind: Kind, mode: Mode, size: usize, gap_us: u64, n: usize, warm: usize) -> St {
    let (mut aw, brd, _hold) = setup(kind, mode).await;
    let total = n + warm;
    let (ack_tx, mut ack_rx) = mpsc::unbounded_channel::<()>();
    let rx = tokio::spawn(async move {
        let mut rd = BufReader::with_capacity(65536, brd);
        let mut buf = Vec::new();
        let mut h = hist();
        for i in 0..total {
            read_frame(&mut rd, &mut buf).await.unwrap();
            let t = now_ns();
            if i >= warm { h.record(t.saturating_sub(get_ts(&buf)).max(1)).unwrap(); }
            ack_tx.send(()).ok();
        }
        h
    });
    let mut f = make_frame(1, 2, size);
    for _ in 0..total {
        set_ts(&mut f, now_ns());
        aw.write_all(&f).await.unwrap();
        ack_rx.recv().await;
        if gap_us > 0 { tokio::time::sleep(Duration::from_micros(gap_us)).await; }
    }
    st(&rx.await.unwrap())
}

pub async fn claim1() {
    println!("## CLAIM 1: relay hop latency (one-way, closed loop, ts at sender just before write -> receiver after read)");
    let modes = [
        Mode::Direct,
        Mode::Relay(None),
        Mode::Relay(Some((HashKind::Sha256, false))),
        Mode::Relay(Some((HashKind::Blake3, false))),
    ];
    for kind in [Kind::Tcp, Kind::Quic] {
        for size in [200usize, 4096] {
            for (gap, n) in [(0u64, 20000usize), (1000, 3000)] {
                for mode in modes {
                    if gap == 1000 && matches!(mode, Mode::Relay(None)) { continue; }
                    let mut p50 = vec![]; let mut p99 = vec![]; let mut p999 = vec![]; let mut mx = vec![];
                    for _ in 0..3 {
                        let s = one_way(kind, mode, size, gap, n, 2000.min(n / 2)).await;
                        p50.push(s.p50); p99.push(s.p99); p999.push(s.p999); mx.push(s.max);
                    }
                    println!("{:?} size={} gap={}us {:<34} p50_us={}  p99_us={}  p99.9_us={}  max_us={}",
                        kind, size, gap, mode.name(), mmm(&p50), mmm(&p99), mmm(&p999), mmm(&mx));
                }
            }
        }
    }
    // fsync-per-message audit (durable audit) on TCP
    for size in [200usize] {
        let mut p50 = vec![]; let mut p99 = vec![];
        for _ in 0..3 {
            let s = one_way(Kind::Tcp, Mode::Relay(Some((HashKind::Sha256, true))), size, 0, 1000, 100).await;
            p50.push(s.p50); p99.push(s.p99);
        }
        println!("Tcp size={} gap=0us {:<34} p50_us={}  p99_us={}  (1000 msgs)", size, Mode::Relay(Some((HashKind::Sha256, true))).name(), mmm(&p50), mmm(&p99));
    }
}

/// Claim 3: worker -> broker -> browser client, 1 KB frames, flat out or paced.
pub async fn terminal(kind: Kind, audit: bool, paced: bool, secs: u64) -> (f64, St, u64) {
    let a = if audit { Some(Audit::new("/tmp/muster-bench-audit.log", HashKind::Sha256, false)) } else { None };
    let broker = Broker::new(4, a);
    let (w, w_srv) = pair(kind).await;
    let (c, c_srv) = pair(kind).await;
    for srv in [w_srv, c_srv] {
        let br = broker.clone();
        tokio::spawn(async move { let k = srv.keep; br.handle(srv.rd, srv.wr, 65536).await; drop(k); });
    }
    let mut ww = w.wr; let mut cw = c.wr;
    ww.write_all(&make_frame(2, 1, HDR)).await.unwrap();
    cw.write_all(&make_frame(2, 2, HDR)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let crd = c.rd;
    let rx = tokio::spawn(async move {
        let mut rd = BufReader::with_capacity(65536, crd);
        let mut buf = Vec::new();
        let mut h = hist();
        let mut bytes = 0u64; let mut frames = 0u64;
        let mut first = None; let mut last = Instant::now();
        loop {
            read_frame(&mut rd, &mut buf).await.unwrap();
            let t = now_ns();
            let ts = get_ts(&buf);
            if ts == 0 { break; }
            if first.is_none() { first = Some(Instant::now()); }
            last = Instant::now();
            h.record(t.saturating_sub(ts).max(1)).unwrap();
            bytes += (buf.len() - 4) as u64; frames += 1;
        }
        let dur = last.duration_since(first.unwrap()).as_secs_f64();
        (bytes as f64 / 1e6 / dur, h, frames)
    });
    let mut f = make_frame(1, 2, 1024);
    let end = Instant::now() + Duration::from_secs(secs);
    if paced {
        // 2 frames per 1 ms tick = ~2 MB/s
        let mut tick = tokio::time::interval(Duration::from_millis(1));
        while Instant::now() < end {
            tick.tick().await;
            for _ in 0..2 { set_ts(&mut f, now_ns()); ww.write_all(&f).await.unwrap(); }
        }
    } else {
        while Instant::now() < end { set_ts(&mut f, now_ns()); ww.write_all(&f).await.unwrap(); }
    }
    let mut fin = make_frame(1, 2, HDR); set_ts(&mut fin, 0);
    ww.write_all(&fin).await.unwrap();
    let (mbs, h, frames) = rx.await.unwrap();
    drop((cw, c.keep));
    (mbs, st(&h), frames)
}

pub async fn claim3() {
    println!("## CLAIM 3: terminal stream worker -> broker -> browser client, 1024 B frames, 5 s per run");
    for kind in [Kind::Tcp, Kind::Quic] {
        for (audit, paced) in [(false, false), (true, false), (false, true)] {
            let (mut m, mut p50, mut p99, mut mx) = (vec![], vec![], vec![], vec![]);
            let mut fr = 0;
            for _ in 0..3 {
                let (a, s, f) = terminal(kind, audit, paced, 5).await;
                m.push(a); p50.push(s.p50 / 1000.0); p99.push(s.p99 / 1000.0); mx.push(s.max / 1000.0); fr = f;
            }
            println!("{:?} audit_per_frame={} {} MB/s={}  frame_latency_ms p50={} p99={} max={}  (frames/run ~{})",
                kind, audit, if paced { "paced~2MB/s" } else { "flat-out" }, mmm(&m), mmm(&p50), mmm(&p99), mmm(&mx), fr);
        }
    }
}
