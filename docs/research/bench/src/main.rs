mod broker; mod hol; mod idle; mod net; mod relay; mod reconnect; mod serde_b;
use net::Kind;

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("relay") => relay::claim1().await,
        Some("term") => relay::claim3().await,
        Some("hol") => hol::claim4(a.get(2).map(|s| s.as_str())).await,
        Some("serde") => serde_b::claim5(),
        Some("reconnect") => reconnect::claim6().await,
        Some("broker") => idle::broker_proc(Kind::parse(&a[2]), a[3].parse().unwrap(), a[4] == "1").await,
        Some("clients") => idle::clients_proc(Kind::parse(&a[2]), a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap(), a[6].parse().unwrap(), a[7].parse().unwrap()).await,
        // idle <kind> <n> <idle_s> <load_s> <rate> <audit 0|1> <port>
        Some("idle") => idle::driver(&a[2], a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap(), a[6].parse().unwrap(), a[7] == "1", a[8].parse().unwrap()),
        _ => eprintln!("usage: bench relay|term|hol [filter]|serde|reconnect|idle <kind> <n> <idle_s> <load_s> <rate> <audit> <port>"),
    }
}
