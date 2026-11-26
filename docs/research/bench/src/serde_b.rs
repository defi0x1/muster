use serde::{Deserialize, Serialize};
use std::hint::black_box;
use std::time::Instant;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
enum Priority { Low, Normal, High }
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct AgentMsg {
    id: u64, ts_ms: u64, from: String, to: String, thread: String, reply_to: Option<u64>,
    kind: String, priority: Priority, tags: Vec<String>, body: String, tokens: u32,
}
fn sample() -> AgentMsg {
    AgentMsg {
        id: 918273645, ts_ms: 1_795_000_000_123, from: "laptop-7f3a".into(), to: "buildbox-21c9".into(),
        thread: "9b2e6f6e-5a0c-4a53-9c1e-3f1d6c7a8b90".into(), reply_to: Some(918273600), kind: "agent.request".into(),
        priority: Priority::Normal, tags: vec!["build".into(), "repo:muster".into(), "ci".into()],
        body: "Run the broker crate tests (release) and report failing ones, max 40 lines.".into(),
        tokens: 1432,
    }
}

fn bench<F: FnMut()>(iters: u64, mut f: F) -> f64 {
    for _ in 0..iters / 10 { f(); }
    let t = Instant::now();
    for _ in 0..iters { f(); }
    t.elapsed().as_nanos() as f64 / iters as f64
}

pub fn claim5() {
    println!("## CLAIM 5: serialization of a typical agent message (1M iterations x 3 reps, ns/op)");
    let m = sample();
    let j = serde_json::to_vec(&m).unwrap();
    let p = postcard::to_allocvec(&m).unwrap();
    let b = bincode::serialize(&m).unwrap();
    println!("sizes: json={} B  postcard={} B  bincode1={} B", j.len(), p.len(), b.len());
    assert_eq!(serde_json::from_slice::<AgentMsg>(&j).unwrap(), m);
    assert_eq!(postcard::from_bytes::<AgentMsg>(&p).unwrap(), m);
    assert_eq!(bincode::deserialize::<AgentMsg>(&b).unwrap(), m);
    let n = 1_000_000;
    let mut rows: Vec<(&str, Vec<f64>, Vec<f64>)> = vec![("serde_json", vec![], vec![]), ("postcard", vec![], vec![]), ("bincode1", vec![], vec![])];
    for _ in 0..3 {
        rows[0].1.push(bench(n, || { black_box(serde_json::to_vec(black_box(&m)).unwrap()); }));
        rows[0].2.push(bench(n, || { black_box(serde_json::from_slice::<AgentMsg>(black_box(&j)).unwrap()); }));
        rows[1].1.push(bench(n, || { black_box(postcard::to_allocvec(black_box(&m)).unwrap()); }));
        rows[1].2.push(bench(n, || { black_box(postcard::from_bytes::<AgentMsg>(black_box(&p)).unwrap()); }));
        rows[2].1.push(bench(n, || { black_box(bincode::serialize(black_box(&m)).unwrap()); }));
        rows[2].2.push(bench(n, || { black_box(bincode::deserialize::<AgentMsg>(black_box(&b)).unwrap()); }));
    }
    // encode into a reused buffer (no allocation)
    let mut re: Vec<Vec<f64>> = vec![vec![], vec![], vec![]];
    let mut vbuf: Vec<u8> = Vec::with_capacity(1024);
    let mut sbuf = [0u8; 1024];
    for _ in 0..3 {
        re[0].push(bench(n, || { vbuf.clear(); serde_json::to_writer(&mut vbuf, black_box(&m)).unwrap(); black_box(&vbuf); }));
        re[1].push(bench(n, || { black_box(postcard::to_slice(black_box(&m), &mut sbuf).unwrap()); }));
        re[2].push(bench(n, || { vbuf.clear(); bincode::serialize_into(&mut vbuf, black_box(&m)).unwrap(); black_box(&vbuf); }));
    }
    println!("encode into reused buffer: serde_json={} postcard={} bincode1={}", crate::net::mmm(&re[0]), crate::net::mmm(&re[1]), crate::net::mmm(&re[2]));
    for (name, e, d) in &rows {
        let t: Vec<f64> = e.iter().zip(d).map(|(a, b)| a + b).collect();
        println!("{:<11} encode_ns={}  decode_ns={}  enc+dec_ns={}", name, crate::net::mmm(e), crate::net::mmm(d), crate::net::mmm(&t));
    }
    // hashing cost for audit chain, same sizes
    use sha2::Digest;
    for sz in [200usize, 4096] {
        let buf = vec![5u8; sz];
        let mut s = vec![]; let mut bl = vec![];
        for _ in 0..3 {
            s.push(bench(n, || { black_box(sha2::Sha256::digest(black_box(&buf))); }));
            bl.push(bench(n, || { black_box(blake3::hash(black_box(&buf))); }));
        }
        println!("hash {} B: sha256_ns={}  blake3_ns={}", sz, crate::net::mmm(&s), crate::net::mmm(&bl));
    }
}
