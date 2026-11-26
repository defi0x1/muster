use std::{any::Any, io, sync::Arc, sync::OnceLock, time::{Duration, Instant}};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use quinn::rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};

pub type Rd = Box<dyn AsyncRead + Send + Unpin>;
pub type Wr = Box<dyn AsyncWrite + Send + Unpin>;
pub struct Io { pub rd: Rd, pub wr: Wr, pub keep: Box<dyn Any + Send> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Tcp, Quic }
impl Kind {
    pub fn parse(s: &str) -> Kind { match s { "tcp" => Kind::Tcp, "quic" => Kind::Quic, _ => panic!("kind tcp|quic") } }
}

pub fn now_ns() -> u64 {
    static E: OnceLock<Instant> = OnceLock::new();
    E.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

// frame = [len u32 BE][body]; body = kind u8 | dst u32 | ts u64 | pad
pub const HDR: usize = 13;
pub fn make_frame(kind: u8, dst: u32, body_len: usize) -> Vec<u8> {
    let mut v = vec![0u8; 4 + body_len.max(HDR)];
    let l = (v.len() - 4) as u32;
    v[..4].copy_from_slice(&l.to_be_bytes());
    v[4] = kind;
    v[5..9].copy_from_slice(&dst.to_be_bytes());
    v
}
pub fn set_ts(f: &mut [u8], ts: u64) { f[9..17].copy_from_slice(&ts.to_be_bytes()) }
pub fn get_ts(f: &[u8]) -> u64 { u64::from_be_bytes(f[9..17].try_into().unwrap()) }
pub fn fdst(f: &[u8]) -> u32 { u32::from_be_bytes(f[5..9].try_into().unwrap()) }

pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R, buf: &mut Vec<u8>) -> io::Result<()> {
    buf.resize(4, 0);
    r.read_exact(&mut buf[..4]).await?;
    let n = u32::from_be_bytes(buf[..4].try_into().unwrap()) as usize;
    buf.resize(4 + n, 0);
    r.read_exact(&mut buf[4..]).await?;
    Ok(())
}

pub fn tcp_io(s: TcpStream) -> Io {
    s.set_nodelay(true).ok();
    let (r, w) = s.into_split();
    Io { rd: Box::new(r), wr: Box::new(w), keep: Box::new(()) }
}
pub async fn tcp_pair() -> (Io, Io) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let (c, s) = tokio::join!(TcpStream::connect(addr), l.accept());
    (tcp_io(c.unwrap()), tcp_io(s.unwrap().0))
}

pub fn transport() -> Arc<quinn::TransportConfig> {
    let mut t = quinn::TransportConfig::default();
    t.max_idle_timeout(Some(Duration::from_secs(120).try_into().unwrap()));
    Arc::new(t)
}
pub fn quic_server_cfg() -> (quinn::ServerConfig, Vec<u8>) {
    let ck = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let cert = ck.cert.der().to_vec();
    let key = PrivatePkcs8KeyDer::from(ck.signing_key.serialize_der());
    let mut sc = quinn::ServerConfig::with_single_cert(vec![CertificateDer::from(cert.clone())], key.into()).unwrap();
    sc.transport_config(transport());
    (sc, cert)
}
pub fn quic_client_cfg(cert: &[u8]) -> quinn::ClientConfig {
    let mut roots = quinn::rustls::RootCertStore::empty();
    roots.add(CertificateDer::from(cert.to_vec())).unwrap();
    let mut cc = quinn::ClientConfig::with_root_certificates(Arc::new(roots)).unwrap();
    cc.transport_config(transport());
    cc
}
pub fn quic_client_endpoint(cert: &[u8]) -> quinn::Endpoint {
    let mut ep = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    ep.set_default_client_config(quic_client_cfg(cert));
    ep
}
pub async fn quic_pair() -> (Io, Io) {
    let (scfg, cert) = quic_server_cfg();
    let sep = quinn::Endpoint::server(scfg, "127.0.0.1:0".parse().unwrap()).unwrap();
    let addr = sep.local_addr().unwrap();
    let cep = quic_client_endpoint(&cert);
    let sep2 = sep.clone();
    let srv = tokio::spawn(async move {
        let conn = sep2.accept().await.unwrap().await.unwrap();
        let (s, mut r) = conn.accept_bi().await.unwrap();
        let mut b = [0u8; 1];
        r.read_exact(&mut b).await.unwrap();
        (conn, s, r)
    });
    let conn = cep.connect(addr, "localhost").unwrap().await.unwrap();
    let (mut s, r) = conn.open_bi().await.unwrap();
    tokio::io::AsyncWriteExt::write_all(&mut s, &[0]).await.unwrap();
    let (sconn, ss, sr) = srv.await.unwrap();
    (
        Io { rd: Box::new(r), wr: Box::new(s), keep: Box::new((cep, conn)) },
        Io { rd: Box::new(sr), wr: Box::new(ss), keep: Box::new((sep, sconn)) },
    )
}
pub async fn pair(k: Kind) -> (Io, Io) { match k { Kind::Tcp => tcp_pair().await, Kind::Quic => quic_pair().await } }

// ---- stats helpers
pub type Hist = hdrhistogram::Histogram<u64>;
pub fn hist() -> Hist { Hist::new_with_bounds(1, 100_000_000_000, 3).unwrap() }
#[derive(Clone, Copy, Debug)]
pub struct St { pub n: u64, pub mean: f64, pub p50: f64, pub p99: f64, pub p999: f64, pub max: f64 }
pub fn st(h: &Hist) -> St {
    let u = |x: u64| x as f64 / 1000.0;
    St { n: h.len(), mean: h.mean() / 1000.0, p50: u(h.value_at_quantile(0.5)), p99: u(h.value_at_quantile(0.99)), p999: u(h.value_at_quantile(0.999)), max: u(h.max()) }
}
pub fn mmm(v: &[f64]) -> String {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    format!("{:.1} [{:.1}..{:.1}]", s[s.len() / 2], s[0], s[s.len() - 1])
}
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03 | 1) }
    pub fn next(&mut self) -> u64 { let mut x = self.0; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.0 = x; x }
    pub fn f64(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
}
