//! Inspects a pushed pack without a repository: index it into an empty temp
//! repo (`git index-pack --stdin`), then read only the objects that are in the
//! pack. Objects the client left out are ones it believes the server already
//! has; we cannot read them, and treat them as unchanged.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command as Proc, Stdio};
use std::time::{Duration, Instant};

use crate::pkt::Command;

#[derive(Debug, Clone)]
pub struct Inspection {
    pub objects: usize,
    pub commits: usize,
    pub elapsed: Duration,
}

pub fn is_workflow_path(p: &str) -> bool {
    p == ".github/workflows" || p.starts_with(".github/workflows/")
}

fn git(dir: &Path) -> Proc {
    let mut c = Proc::new("git");
    c.arg("-C").arg(dir).env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", "/dev/null");
    c
}

fn short(oid: &str) -> &str {
    &oid[..oid.len().min(10)]
}

/// Long-running `git cat-file --batch` over the temp repo.
struct Odb {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Odb {
    fn open(dir: &Path) -> std::io::Result<Odb> {
        let mut child = git(dir).args(["cat-file", "--batch"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Ok(Odb { child, stdin, stdout })
    }

    fn get(&mut self, oid: &str) -> std::io::Result<Option<(String, Vec<u8>)>> {
        writeln!(self.stdin, "{oid}")?;
        self.stdin.flush()?;
        let mut header = String::new();
        self.stdout.read_line(&mut header)?;
        let parts: Vec<&str> = header.split_whitespace().collect();
        if parts.len() != 3 {
            return Ok(None); // "<oid> missing"
        }
        let size: usize = parts[2].parse().map_err(|_| std::io::Error::other("bad size"))?;
        let mut data = vec![0; size + 1];
        self.stdout.read_exact(&mut data)?;
        data.pop();
        Ok(Some((parts[1].to_string(), data)))
    }
}

impl Drop for Odb {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn parse_tree(data: &[u8], oid_len: usize) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let Some(sp) = data[i..].iter().position(|&b| b == b' ') else { break };
        let Some(nul) = data[i + sp..].iter().position(|&b| b == 0) else { break };
        let mode = String::from_utf8_lossy(&data[i..i + sp]).into_owned();
        let name = String::from_utf8_lossy(&data[i + sp + 1..i + sp + nul]).into_owned();
        let start = i + sp + nul + 1;
        if start + oid_len > data.len() {
            break;
        }
        let oid: String = data[start..start + oid_len].iter().map(|b| format!("{b:02x}")).collect();
        out.push((mode, name, oid));
        i = start + oid_len;
    }
    out
}

/// Checks the pack for one allowed ref update. `Err` carries the reason shown to the pusher.
pub fn inspect(pack: &[u8], cmd: &Command, max_blob: u64, tmp_root: &Path) -> Result<Inspection, String> {
    let start = Instant::now();
    let done = |objects, commits| Ok(Inspection { objects, commits, elapsed: start.elapsed() });

    if pack.is_empty() {
        // The new tip is an object the server already has.
        if cmd.is_create() || cmd.old == cmd.new {
            return done(0, 0);
        }
        return Err(format!(
            "cannot prove {} -> {} is a fast-forward: the push carries no objects",
            short(&cmd.old),
            short(&cmd.new)
        ));
    }
    if !pack.starts_with(b"PACK") {
        return Err("data after the ref commands is not a pack".into());
    }

    let tmp = tempfile::Builder::new().prefix("push-").tempdir_in(tmp_root).map_err(|e| format!("proxy temp dir: {e}"))?;
    let dir = tmp.path();
    let sha256 = cmd.new.len() == 64;
    let oid_len = if sha256 { 32 } else { 20 };
    let mut init = git(dir);
    init.args(["init", "--bare", "-q"]);
    if sha256 {
        init.arg("--object-format=sha256");
    }
    let st = init.arg(".").status().map_err(|e| format!("git init: {e}"))?;
    if !st.success() {
        return Err("proxy could not create a temp repo".into());
    }

    // index-pack resolves every delta from the pack alone. A thin pack
    // (deltas against objects the server has) fails here.
    let mut ip = git(dir)
        .args(["index-pack", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("index-pack: {e}"))?;
    let mut stdin = ip.stdin.take().unwrap();
    let pack_owned = pack.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&pack_owned);
    });
    let out = ip.wait_with_output().map_err(|e| format!("index-pack: {e}"))?;
    let _ = writer.join();
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().find(|l| l.starts_with("fatal")).unwrap_or(err.trim());
        return Err(format!("pack is not self-contained or is corrupt ({})", line.trim()));
    }

    // Every object in the pack, with its full (undeltified) size.
    let out = git(dir)
        .args(["cat-file", "--batch-all-objects", "--batch-check=%(objectname) %(objecttype) %(objectsize)"])
        .output()
        .map_err(|e| format!("cat-file: {e}"))?;
    let mut objects: HashMap<String, (String, u64)> = HashMap::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let p: Vec<&str> = line.split(' ').collect();
        if p.len() == 3 {
            objects.insert(p[0].into(), (p[1].into(), p[2].parse().unwrap_or(u64::MAX)));
        }
    }

    let mut odb = Odb::open(dir).map_err(|e| format!("cat-file: {e}"))?;
    let io = |e: std::io::Error| format!("reading pack: {e}");

    // Commits reachable from the new tip inside the pack. Parents outside the
    // pack are the boundary the client assumed the server has.
    let mut commits: Vec<(String, String)> = Vec::new(); // (commit, tree)
    let mut found_old = false;
    let mut seen = HashSet::new();
    let mut queue = VecDeque::from([cmd.new.clone()]);
    while let Some(c) = queue.pop_front() {
        if c == cmd.old {
            found_old = true;
            continue;
        }
        if !seen.insert(c.clone()) || !objects.get(&c).is_some_and(|(t, _)| t == "commit") {
            continue;
        }
        let (_, data) = odb.get(&c).map_err(io)?.ok_or("commit vanished")?;
        let text = String::from_utf8_lossy(&data);
        let mut tree = String::new();
        for line in text.lines() {
            if line.is_empty() {
                break;
            }
            if let Some(t) = line.strip_prefix("tree ") {
                tree = t.to_string();
            } else if let Some(p) = line.strip_prefix("parent ") {
                queue.push_back(p.to_string());
            }
        }
        commits.push((c, tree));
    }

    if !cmd.is_create() && cmd.new != cmd.old {
        if !objects.contains_key(&cmd.new) {
            return Err(format!("cannot prove {} -> {} is a fast-forward: new tip is not in the pack", short(&cmd.old), short(&cmd.new)));
        }
        if !found_old {
            return Err(format!(
                "not a fast-forward: {} is not an ancestor of {} (force push is not allowed)",
                short(&cmd.old),
                short(&cmd.new)
            ));
        }
    }

    // Walk only trees that are in the pack: anything in the pack under
    // .github/workflows is a change there.
    let mut blob_paths: HashMap<String, String> = HashMap::new();
    let mut seen_trees = HashSet::new();
    let mut workflow_tree: Option<String> = None;
    for (_, root) in &commits {
        let mut stack = vec![(root.clone(), String::new())];
        while let Some((tree, prefix)) = stack.pop() {
            if !seen_trees.insert((tree.clone(), prefix.clone())) || !objects.contains_key(&tree) {
                continue;
            }
            let (_, data) = odb.get(&tree).map_err(io)?.ok_or("tree vanished")?;
            for (mode, name, oid) in parse_tree(&data, oid_len) {
                if !objects.contains_key(&oid) {
                    continue; // unchanged: the server already has it
                }
                let path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
                if is_workflow_path(&path) {
                    if mode != "40000" {
                        return Err(format!("changes under .github/workflows are not allowed ({path})"));
                    }
                    // A changed workflows tree with no new blob is a delete or rename; keep looking for a file to name.
                    workflow_tree.get_or_insert(path.clone());
                }
                if mode == "40000" {
                    stack.push((oid, path));
                } else {
                    blob_paths.entry(oid).or_insert(path);
                }
            }
        }
    }

    if let Some(path) = workflow_tree {
        return Err(format!("changes under .github/workflows are not allowed ({path})"));
    }

    for (oid, (kind, size)) in &objects {
        if kind == "blob" && *size > max_blob {
            let path = blob_paths.get(oid).map(String::as_str).unwrap_or("(not in any pushed tree)");
            return Err(format!(
                "file {path} is {} bytes, over the {} byte limit; put large files in storage",
                size, max_blob
            ));
        }
    }

    let n = objects.len();
    let c = commits.len();
    drop(odb);
    drop(tmp); // deletes the temp repo
    done(n, c)
}
