//! Real `git` against a local upstream (`git http-backend`) through the proxy.
//! Temp repos go under $SP6_TMP (default: the session scratchpad sp6/ folder).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sp6_git_proxy::proxy::{self, ProxyConfig, ProxyState};
use sp6_git_proxy::upstream::{self, UpstreamState};

const USER: &str = "muster-proxy";
const PASS: &str = "s3cret-installation-token";
const MB: usize = 1024 * 1024;

fn tmp_base() -> PathBuf {
    PathBuf::from(std::env::var("SP6_TMP").unwrap_or_else(|_| {
        "/private/tmp/claude-501/-Users-0x1-Documents-agentics/2fd9c7f2-6655-4cdc-9104-d5f19bc43519/scratchpad/sp6".into()
    }))
}

struct Env {
    dir: PathBuf,
    up: Arc<UpstreamState>,
    proxy: Arc<ProxyState>,
    up_port: u16,
    proxy_port: u16,
}

impl Env {
    fn new(name: &str, tweak: impl FnOnce(&mut ProxyConfig)) -> Env {
        let dir = tmp_base().join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("up")).unwrap();
        std::fs::create_dir_all(dir.join("proxy-tmp")).unwrap();
        let bare = dir.join("up/repo.git");
        ok(git(&dir, &["init", "--bare", "-q", "-b", "main", bare.to_str().unwrap()]));
        ok(git(&bare, &["config", "receive.advertisePushOptions", "true"]));

        // Seed: main with a workflow, plus another task's branch.
        let seed = dir.join("seed");
        ok(git(&dir, &["init", "-q", "-b", "main", "seed"]));
        write(&seed, "README.md", b"hello\n");
        write(&seed, ".github/workflows/ci.yml", b"on: push\njobs: {}\n");
        commit(&seed, "seed");
        ok(git(&seed, &["checkout", "-q", "-b", "muster/other-task"]));
        write(&seed, "other.txt", b"other\n");
        commit(&seed, "other task");
        ok(git(&seed, &["push", "-q", bare.to_str().unwrap(), "main", "muster/other-task"]));

        let mut cfg = ProxyConfig {
            upstream: String::new(),
            repo: "repo.git".into(),
            user: USER.into(),
            pass: PASS.into(),
            max_body: 200 * MB,
            max_blob: 5 * MB as u64,
            tmp_root: dir.join("proxy-tmp"),
            advertise_no_thin: true,
        };
        tweak(&mut cfg);
        let up = UpstreamState::new(dir.join("up"), USER, PASS);
        let up_l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let px_l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let up_port = up_l.local_addr().unwrap().port();
        let proxy_port = px_l.local_addr().unwrap().port();
        cfg.upstream = format!("http://127.0.0.1:{up_port}");
        let proxy = ProxyState::new(cfg);
        let (up2, px2) = (up.clone(), proxy.clone());
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
            rt.block_on(async move {
                up_l.set_nonblocking(true).unwrap();
                px_l.set_nonblocking(true).unwrap();
                let up_l = tokio::net::TcpListener::from_std(up_l).unwrap();
                let px_l = tokio::net::TcpListener::from_std(px_l).unwrap();
                let a = axum::serve(up_l, upstream::router(up2));
                let b = axum::serve(px_l, proxy::router(px2));
                let _ = tokio::join!(a, b);
            });
        });
        Env { dir, up, proxy, up_port, proxy_port }
    }

    fn proxy_url(&self, task: &str) -> String {
        format!("http://127.0.0.1:{}/task/{task}/repo.git", self.proxy_port)
    }

    fn direct_url(&self) -> String {
        format!("http://{USER}:{PASS}@127.0.0.1:{}/repo.git", self.up_port)
    }

    /// Clone through the proxy as task `t1` and start branch muster/t1.
    fn worker(&self) -> PathBuf {
        let w = self.dir.join("w");
        ok(git(&self.dir, &["clone", "-q", &self.proxy_url("t1"), "w"]));
        ok(git(&w, &["checkout", "-q", "-b", "muster/t1"]));
        w
    }

    fn upstream_ref(&self, r: &str) -> Option<String> {
        let o = git(&self.dir.join("up/repo.git"), &["rev-parse", "--verify", "-q", r]);
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    fn receive_posts(&self) -> usize {
        self.up.receive_posts.load(Ordering::SeqCst)
    }

    /// The push must fail with `reason` in git's output and never reach upstream.
    fn assert_refused(&self, w: &Path, args: &[&str], reason: &str) -> String {
        let before = self.receive_posts();
        let main = self.upstream_ref("refs/heads/main");
        let t1 = self.upstream_ref("refs/heads/muster/t1");
        let o = git(w, args);
        let err = String::from_utf8_lossy(&o.stderr).to_string();
        assert!(!o.status.success(), "push should fail: {err}");
        assert!(err.contains(reason), "expected {reason:?} in:\n{err}");
        assert!(err.contains("[remote rejected]") || err.contains("remote unpack failed"), "{err}");
        assert_eq!(self.receive_posts(), before, "upstream was contacted");
        assert_eq!(self.upstream_ref("refs/heads/main"), main);
        assert_eq!(self.upstream_ref("refs/heads/muster/t1"), t1);
        eprintln!("--- git output ---\n{err}");
        err
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        // Proxy temp dirs must be gone after every push.
        let left = std::fs::read_dir(self.dir.join("proxy-tmp")).map(|d| d.count()).unwrap_or(0);
        if !std::thread::panicking() {
            assert_eq!(left, 0, "proxy left temp data");
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

fn git(dir: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "/usr/bin/false")
        .env("HOME", dir)
        .env("GIT_AUTHOR_NAME", "w")
        .env("GIT_AUTHOR_EMAIL", "w@example.invalid")
        .env("GIT_COMMITTER_NAME", "w")
        .env("GIT_COMMITTER_EMAIL", "w@example.invalid")
        .output()
        .unwrap()
}

fn ok(o: Output) -> Output {
    assert!(o.status.success(), "git failed:\n{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    o
}

fn write(repo: &Path, path: &str, data: &[u8]) {
    let p = repo.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

fn commit(repo: &Path, msg: &str) {
    ok(git(repo, &["add", "-A"]));
    ok(git(repo, &["commit", "-q", "-m", msg]));
}

fn head(repo: &Path) -> String {
    String::from_utf8_lossy(&ok(git(repo, &["rev-parse", "HEAD"])).stdout).trim().to_string()
}

/// Incompressible bytes (xorshift), so pack size matches file size.
fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(2).wrapping_add(1);
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.extend_from_slice(&x.to_le_bytes());
    }
    out.truncate(len);
    out
}

#[test]
fn clone_and_fetch_through_proxy() {
    let env = Env::new("clone", |_| {});
    let w = env.worker();
    assert!(w.join(".github/workflows/ci.yml").exists());
    // Upstream moves on; the worker fetches through the proxy.
    let seed = env.dir.join("seed");
    ok(git(&seed, &["checkout", "-q", "main"]));
    write(&seed, "news.txt", b"news\n");
    commit(&seed, "news");
    ok(git(&seed, &["push", "-q", env.dir.join("up/repo.git").to_str().unwrap(), "main"]));
    ok(git(&w, &["fetch", "-q", "origin"]));
    let fetched = String::from_utf8_lossy(&ok(git(&w, &["rev-parse", "origin/main"])).stdout).trim().to_string();
    assert_eq!(Some(fetched), env.upstream_ref("refs/heads/main"));
    // No credential was ever configured on the worker side.
    let url = String::from_utf8_lossy(&ok(git(&w, &["remote", "get-url", "origin"])).stdout).to_string();
    assert!(!url.contains(PASS));
}

#[test]
fn upstream_requires_the_credential() {
    let env = Env::new("auth", |_| {});
    let url = format!("http://127.0.0.1:{}/repo.git", env.up_port);
    let o = git(&env.dir, &["ls-remote", &url]);
    assert!(!o.status.success(), "upstream must refuse a client without the credential");
}

#[test]
fn allowed_push_to_own_branch_create_then_fast_forward() {
    let env = Env::new("allowed", |_| {});
    let w = env.worker();
    write(&w, "src/a.txt", &noise(300_000, 1)); // big enough that the next push deltas against it
    write(&w, ".github/CODEOWNERS", b"* @someone\n"); // .github but not workflows: allowed
    commit(&w, "one");
    ok(git(&w, &["push", "-q", "origin", "muster/t1"]));
    assert_eq!(env.upstream_ref("refs/heads/muster/t1"), Some(head(&w)));

    let mut data = noise(300_000, 1);
    data[1000] ^= 0xff;
    write(&w, "src/a.txt", &data);
    commit(&w, "two");
    ok(git(&w, &["push", "-q", "origin", "muster/t1"]));
    assert_eq!(env.upstream_ref("refs/heads/muster/t1"), Some(head(&w)));
    let log = env.proxy.log.lock().unwrap().clone();
    assert!(log.iter().all(|l| l.decision == "forwarded"), "{log:?}");
}

#[test]
fn refuses_main() {
    let env = Env::new("main", |_| {});
    let w = env.worker();
    ok(git(&w, &["checkout", "-q", "main"]));
    write(&w, "x.txt", b"x\n");
    commit(&w, "to main");
    env.assert_refused(&w, &["push", "origin", "main"], "only refs/heads/muster/t1 may be pushed");
}

#[test]
fn refuses_other_task_branch() {
    let env = Env::new("other", |_| {});
    let w = env.worker();
    ok(git(&w, &["checkout", "-q", "-B", "muster/other-task", "origin/muster/other-task"]));
    write(&w, "x.txt", b"x\n");
    commit(&w, "fast-forward on someone else's branch");
    env.assert_refused(&w, &["push", "origin", "muster/other-task"], "only refs/heads/muster/t1 may be pushed");
}

#[test]
fn refuses_force_push() {
    let env = Env::new("force", |_| {});
    let w = env.worker();
    write(&w, "x.txt", b"x\n");
    commit(&w, "one");
    ok(git(&w, &["push", "-q", "origin", "muster/t1"]));
    write(&w, "x.txt", b"rewritten\n");
    ok(git(&w, &["commit", "-q", "-a", "--amend", "-m", "one, rewritten"]));
    env.assert_refused(&w, &["push", "-f", "origin", "muster/t1"], "not a fast-forward");
}

#[test]
fn refuses_force_push_backwards() {
    // Reset to an older commit: the pack is empty, so ancestry cannot be shown.
    let env = Env::new("backwards", |_| {});
    let w = env.worker();
    write(&w, "x.txt", b"1\n");
    commit(&w, "one");
    write(&w, "x.txt", b"2\n");
    commit(&w, "two");
    ok(git(&w, &["push", "-q", "origin", "muster/t1"]));
    ok(git(&w, &["reset", "-q", "--hard", "HEAD~1"]));
    env.assert_refused(&w, &["push", "-f", "origin", "muster/t1"], "cannot prove");
}

#[test]
fn refuses_delete() {
    let env = Env::new("delete", |_| {});
    let w = env.worker();
    write(&w, "x.txt", b"x\n");
    commit(&w, "one");
    ok(git(&w, &["push", "-q", "origin", "muster/t1"]));
    env.assert_refused(&w, &["push", "origin", ":muster/t1"], "deleting the branch is not allowed");
}

#[test]
fn refuses_tag() {
    let env = Env::new("tag", |_| {});
    let w = env.worker();
    ok(git(&w, &["tag", "v1"]));
    env.assert_refused(&w, &["push", "origin", "v1"], "tags may not be pushed");
}

#[test]
fn refuses_multi_ref_with_one_bad_ref() {
    let env = Env::new("multi", |_| {});
    let w = env.worker();
    write(&w, "x.txt", b"x\n");
    commit(&w, "task work");
    ok(git(&w, &["checkout", "-q", "main"]));
    write(&w, "y.txt", b"y\n");
    commit(&w, "main work");
    let err = env.assert_refused(&w, &["push", "origin", "muster/t1", "main"], "only refs/heads/muster/t1 may be pushed");
    assert!(err.contains("another ref in this push was refused"), "{err}");
    assert_eq!(env.upstream_ref("refs/heads/muster/t1"), None);
}

#[test]
fn refuses_workflow_change() {
    let env = Env::new("workflow", |_| {});
    let w = env.worker();
    write(&w, ".github/workflows/x.yml", b"on: push\njobs: {evil: {runs-on: ubuntu-latest}}\n");
    commit(&w, "add workflow");
    env.assert_refused(&w, &["push", "origin", "muster/t1"], "changes under .github/workflows are not allowed (.github/workflows/x.yml)");
}

#[test]
fn refuses_workflow_change_in_an_earlier_commit() {
    // Added then removed: the tip is clean but history carries it.
    let env = Env::new("workflow-hist", |_| {});
    let w = env.worker();
    write(&w, ".github/workflows/ci.yml", b"on: push\njobs: {changed: {}}\n");
    commit(&w, "edit workflow");
    ok(git(&w, &["checkout", "-q", "HEAD~1", "--", ".github/workflows/ci.yml"]));
    commit(&w, "restore workflow");
    env.assert_refused(&w, &["push", "origin", "muster/t1"], "changes under .github/workflows are not allowed");
}

#[test]
fn refuses_workflow_replace() {
    let env = Env::new("workflow-del", |_| {});
    let w = env.worker();
    write(&w, ".github/workflows/other.yml", b"on: push\n");
    ok(git(&w, &["rm", "-q", ".github/workflows/ci.yml"]));
    commit(&w, "drop ci, add other");
    env.assert_refused(&w, &["push", "origin", "muster/t1"], "(.github/workflows/other.yml)");
}

#[test]
fn gap_removing_the_whole_workflows_dir_is_not_seen() {
    // KNOWN GAP. Deleting the last workflow file removes the `workflows` entry
    // from the .github tree. The pack holds the new .github tree but not the
    // parent's, so the proxy cannot tell a workflows dir was there. Forwarded.
    // Fix in crates/git-proxy: read the parent's .github tree (GitHub REST
    // trees API with the installation token), or rely on the token having no
    // `workflows` permission.
    let env = Env::new("workflow-rmdir", |_| {});
    let w = env.worker();
    ok(git(&w, &["rm", "-q", ".github/workflows/ci.yml"]));
    write(&w, ".github/keep", b"k\n");
    commit(&w, "drop ci");
    ok(git(&w, &["push", "-q", "origin", "muster/t1"]));
    assert_eq!(env.upstream_ref("refs/heads/muster/t1"), Some(head(&w)));
}

#[test]
fn refuses_oversize_blob() {
    let env = Env::new("blob", |_| {});
    let w = env.worker();
    write(&w, "data/big.bin", &noise(6 * MB, 7));
    commit(&w, "big file");
    env.assert_refused(&w, &["push", "origin", "muster/t1"], "file data/big.bin is 6291456 bytes, over the 5242880 byte limit");
}

#[test]
fn refuses_oversize_push() {
    let env = Env::new("bigpush", |c| c.max_body = 2 * MB);
    let w = env.worker();
    for i in 0..4 {
        write(&w, &format!("f{i}.bin"), &noise(MB, i + 10));
    }
    commit(&w, "4 MB of small files");
    env.assert_refused(&w, &["push", "origin", "muster/t1"], "over the 2097152 byte limit");
}

#[test]
fn refuses_push_options() {
    let env = Env::new("pushopt", |_| {});
    let w = env.worker();
    write(&w, "x.txt", b"x\n");
    commit(&w, "one");
    env.assert_refused(&w, &["push", "-o", "ci.skip", "origin", "muster/t1"], "push options are not allowed");
}

#[test]
fn without_no_thin_the_update_pack_is_thin_and_cannot_be_inspected() {
    // Shows why the proxy advertises no-thin: without it, an update deltas
    // against objects only the server has, and index-pack cannot resolve them.
    let env = Env::new("thin", |c| c.advertise_no_thin = false);
    let w = env.worker();
    let data = noise(300_000, 3);
    write(&w, "a.bin", &data);
    commit(&w, "one");
    ok(git(&w, &["push", "-q", "origin", "muster/t1"]));
    let mut d2 = data.clone();
    d2[10] ^= 1;
    write(&w, "a.bin", &d2);
    commit(&w, "two");
    env.assert_refused(&w, &["push", "origin", "muster/t1"], "pack is not self-contained");
}

#[test]
fn stale_old_is_refused_by_upstream_compare_and_swap() {
    // The proxy does not check that `old` is the current tip; receive-pack does,
    // atomically. Two clones of the same task push in turn.
    let env = Env::new("stale", |_| {});
    let w = env.worker();
    write(&w, "x.txt", b"x\n");
    commit(&w, "one");
    ok(git(&w, &["push", "-q", "origin", "muster/t1"]));
    let w2 = env.dir.join("w2");
    ok(git(&env.dir, &["clone", "-q", "-b", "muster/t1", &env.proxy_url("t1"), "w2"]));
    write(&w2, "y.txt", b"y\n");
    commit(&w2, "from w2");
    ok(git(&w2, &["push", "-q", "origin", "muster/t1"]));
    // w still has "one" as the tip. git itself would refuse ("fetch first"),
    // so send a hand-made request: old = "one", new = w's commit on top of it.
    // By ancestry it is a fast-forward, so the proxy passes it; upstream must
    // refuse because "one" is no longer the tip.
    let one = head(&w);
    write(&w, "z.txt", b"z\n");
    commit(&w, "from w");
    let new = head(&w);
    let tip_w2 = env.upstream_ref("refs/heads/muster/t1");
    let mut po = Command::new("git")
        .current_dir(&w)
        .args(["pack-objects", "--stdout", "--revs", "-q"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    po.stdin.take().unwrap().write_all(format!("{new}\n^{one}\n").as_bytes()).unwrap();
    let pack = po.wait_with_output().unwrap().stdout;
    let mut body = sp6_git_proxy::pkt::encode(format!("{one} {new} refs/heads/muster/t1\0report-status\n").as_bytes());
    body.extend_from_slice(b"0000");
    body.extend_from_slice(&pack);
    std::fs::write(env.dir.join("req.bin"), &body).unwrap();
    let out = Command::new("curl")
        .args(["-s", "-H", "Content-Type: application/x-git-receive-pack-request", "--data-binary"])
        .arg(format!("@{}", env.dir.join("req.bin").display()))
        .arg(format!("{}/git-receive-pack", env.proxy_url("t1")))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    eprintln!("upstream answer: {text:?}");
    assert!(text.contains("ng refs/heads/muster/t1"), "{text}");
    assert_eq!(env.upstream_ref("refs/heads/muster/t1"), tip_w2);
    assert_eq!(env.proxy.log.lock().unwrap().last().unwrap().decision, "forwarded");
}

/// Overhead on a ~50 MB push: direct to upstream vs through the proxy.
/// Run: cargo test --release --test push -- --ignored --nocapture overhead
#[test]
#[ignore]
fn overhead_50mb() {
    let runs = 5;
    let mut direct = Vec::new();
    let mut proxied = Vec::new();
    let mut inspect = Vec::new();
    for r in 0..runs {
        for via_proxy in [false, true] {
            let env = Env::new(&format!("bench-{r}-{via_proxy}"), |_| {});
            let w = env.worker();
            for i in 0..50 {
                write(&w, &format!("data/f{i:02}.bin"), &noise(MB, (r * 100 + i) as u64 + 1));
            }
            commit(&w, "50 MB");
            let url = if via_proxy { env.proxy_url("t1") } else { env.direct_url() };
            let t = Instant::now();
            ok(git(&w, &["push", "-q", &url, "muster/t1"]));
            let el = t.elapsed();
            assert_eq!(env.upstream_ref("refs/heads/muster/t1"), Some(head(&w)));
            if via_proxy {
                proxied.push(el);
                inspect.push(env.proxy.log.lock().unwrap().last().unwrap().inspect);
                let bytes = env.proxy.log.lock().unwrap().last().unwrap().body_bytes;
                eprintln!("run {r}: proxy {el:?} (inspect {:?}, body {bytes} bytes)", inspect.last().unwrap());
            } else {
                direct.push(el);
                eprintln!("run {r}: direct {el:?}");
            }
        }
    }
    let med = |v: &mut Vec<Duration>| {
        v.sort();
        v[v.len() / 2]
    };
    let (d, p, i) = (med(&mut direct), med(&mut proxied), med(&mut inspect));
    eprintln!("median direct {d:?}, proxy {p:?}, overhead {:?}, of which inspection {i:?}", p.saturating_sub(d));
}
