use crate::net::*;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncWriteExt, BufReader};

#[derive(Clone, Copy, Debug)]
pub enum HashKind { Sha256, Blake3 }
pub struct Audit { f: std::fs::File, prev: [u8; 32], kind: HashKind, seq: u64, fsync: bool, line: Vec<u8> }
impl Audit {
    pub fn new(path: &str, kind: HashKind, fsync: bool) -> Audit {
        Audit { f: std::fs::File::create(path).unwrap(), prev: [0; 32], kind, seq: 0, fsync, line: Vec::with_capacity(256) }
    }
    pub fn record(&mut self, src: u32, dst: u32, len: usize, verdict: u8) {
        self.seq += 1;
        let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        self.line.clear();
        write!(self.line, "{} {} {} {} {} {} ", self.seq, wall, src, dst, len, verdict).unwrap();
        let h: [u8; 32] = match self.kind {
            HashKind::Sha256 => { let mut d = Sha256::new(); d.update(self.prev); d.update(&self.line); d.finalize().into() }
            HashKind::Blake3 => { let mut d = blake3::Hasher::new(); d.update(&self.prev); d.update(&self.line); *d.finalize().as_bytes() }
        };
        for b in h { write!(self.line, "{:02x}", b).unwrap(); }
        self.line.push(b'\n');
        self.f.write_all(&self.line).unwrap();
        if self.fsync { self.f.sync_data().unwrap(); }
        self.prev = h;
    }
}

pub struct Policy { pub deny: HashSet<u32> }
type PeerWr = Arc<tokio::sync::Mutex<Wr>>;
pub struct Broker {
    peers: Mutex<HashMap<u32, PeerWr>>,
    policy: HashMap<u32, Policy>,
    audit: Option<Mutex<Audit>>,
}
impl Broker {
    pub fn new(n: u32, audit: Option<Audit>) -> Arc<Broker> {
        let policy = (1..=n.max(4)).map(|i| (i, Policy { deny: [999_999u32].into_iter().collect() })).collect();
        Arc::new(Broker { peers: Mutex::new(HashMap::new()), policy, audit: audit.map(Mutex::new) })
    }
    pub async fn handle(self: Arc<Self>, rd: Rd, wr: Wr, bufcap: usize) {
        let mut rd = BufReader::with_capacity(bufcap, rd);
        let mut buf = Vec::with_capacity(2048);
        if read_frame(&mut rd, &mut buf).await.is_err() || buf[4] != 2 { return; }
        let id = fdst(&buf);
        let wr: PeerWr = Arc::new(tokio::sync::Mutex::new(wr));
        self.peers.lock().unwrap().insert(id, wr.clone());
        while read_frame(&mut rd, &mut buf).await.is_ok() {
            match buf[4] {
                0 => { buf[4] = 3; if wr.lock().await.write_all(&buf).await.is_err() { break; } }
                1 => {
                    let dst = fdst(&buf);
                    let allowed = self.policy.get(&id).map_or(false, |p| !p.deny.contains(&dst));
                    if let Some(a) = &self.audit { a.lock().unwrap().record(id, dst, buf.len() - 4, allowed as u8); }
                    if !allowed { continue; }
                    let w = self.peers.lock().unwrap().get(&dst).cloned();
                    if let Some(w) = w { if w.lock().await.write_all(&buf).await.is_err() { /* peer gone */ } }
                }
                _ => {}
            }
        }
        self.peers.lock().unwrap().remove(&id);
    }
}
