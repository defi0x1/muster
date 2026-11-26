//! Inspects a pushed pack without a repository: index it into an empty temp repository
//! (`git index-pack --stdin`), then read only the objects that are in the pack. Objects the client
//! left out are ones it believes the server already has; they cannot be read and count as unchanged.
//!
//! Everything here is blocking (child processes and pipes). Call it from `spawn_blocking`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command as Proc, Stdio};

use crate::pkt::Command;

/// Why a pack was not accepted.
#[derive(Debug, thiserror::Error)]
pub(crate) enum InspectError {
    /// A policy refusal; the text is shown to the pusher.
    #[error("{0}")]
    Refused(String),
    /// The proxy could not run the inspection. The push is refused (fail closed).
    #[error("{0}")]
    Internal(String),
}

impl From<io::Error> for InspectError {
    fn from(e: io::Error) -> Self {
        InspectError::Internal(e.to_string())
    }
}

fn refused<T>(reason: String) -> Result<T, InspectError> {
    Err(InspectError::Refused(reason))
}

/// What an accepted pack held.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Inspection {
    pub objects: usize,
    pub commits: usize,
}

/// The pack part of a spooled push body.
pub(crate) struct PackSource<'a> {
    pub file: &'a mut File,
    pub offset: u64,
    pub len: u64,
}

fn is_workflow_path(p: &str) -> bool {
    p == ".github/workflows" || p.starts_with(".github/workflows/")
}

/// `git` with no system or global config, a minimal environment, run in `dir`.
pub(crate) fn git(dir: &Path) -> Proc {
    let mut c = Proc::new("git");
    c.arg("-C")
        .arg(dir)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("LC_ALL", "C");
    c
}

fn short(oid: &str) -> &str {
    &oid[..oid.len().min(10)]
}

/// A long-running `git cat-file --batch` over the temp repository.
struct Odb {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Odb {
    fn open(dir: &Path) -> io::Result<Odb> {
        let mut child = git(dir)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("cat-file pipes missing"));
        };
        Ok(Odb {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        })
    }

    /// The object's type and content, or `None` if it is not in the pack.
    fn get(&mut self, oid: &str) -> io::Result<Option<(String, Vec<u8>)>> {
        writeln!(self.stdin, "{oid}")?;
        self.stdin.flush()?;
        let mut header = String::new();
        self.stdout.read_line(&mut header)?;
        let parts: Vec<&str> = header.split_whitespace().collect();
        let [_, kind, size] = parts[..] else {
            return Ok(None); // "<oid> missing"
        };
        let size: usize = size
            .parse()
            .map_err(|_| io::Error::other("cat-file: bad size"))?;
        let mut data = vec![0; size + 1];
        self.stdout.read_exact(&mut data)?;
        data.pop(); // trailing LF
        Ok(Some((kind.to_string(), data)))
    }
}

impl Drop for Odb {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Entries of a raw tree object: (mode, name, hex oid).
fn parse_tree(data: &[u8], oid_len: usize) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut rest = data;
    while !rest.is_empty() {
        let Some(sp) = rest.iter().position(|&b| b == b' ') else {
            break;
        };
        let Some(nul) = rest[sp..].iter().position(|&b| b == 0).map(|n| sp + n) else {
            break;
        };
        let Some(raw) = rest.get(nul + 1..nul + 1 + oid_len) else {
            break;
        };
        let mode = String::from_utf8_lossy(&rest[..sp]).into_owned();
        let name = String::from_utf8_lossy(&rest[sp + 1..nul]).into_owned();
        let oid = raw.iter().map(|b| format!("{b:02x}")).collect();
        out.push((mode, name, oid));
        rest = &rest[nul + 1 + oid_len..];
    }
    out
}

/// Feeds the pack to `git index-pack --stdin` in `dir`.
fn index_pack(dir: &Path, pack: &mut PackSource<'_>) -> Result<(), InspectError> {
    let mut child = git(dir)
        .args(["index-pack", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(InspectError::Internal("index-pack stdin missing".into()));
    };
    pack.file.seek(SeekFrom::Start(pack.offset))?;
    let src = Read::take(&mut *pack.file, pack.len);
    // Write stdin on its own thread so a full stderr pipe cannot deadlock us.
    let out = std::thread::scope(|s| {
        let writer = s.spawn(move || {
            let mut src = src;
            // index-pack may exit early on a bad pack; a broken pipe is expected then.
            let _ = io::copy(&mut src, &mut stdin);
        });
        let out = child.wait_with_output();
        let _ = writer.join();
        out
    })?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let line = err
        .lines()
        .find(|l| l.starts_with("fatal"))
        .unwrap_or(err.trim());
    refused(format!(
        "pack is not self-contained or is corrupt ({})",
        line.trim()
    ))
}

/// Checks the pack for one allowed ref update. Temp data goes under `tmp_root` and is deleted
/// before this returns.
pub(crate) fn inspect(
    mut pack: PackSource<'_>,
    cmd: &Command,
    max_blob: u64,
    tmp_root: &Path,
) -> Result<Inspection, InspectError> {
    if pack.len == 0 {
        // The new tip is an object the server already has.
        if cmd.is_create() || cmd.old == cmd.new {
            return Ok(Inspection {
                objects: 0,
                commits: 0,
            });
        }
        return refused(format!(
            "cannot prove {} -> {} is a fast-forward: the push carries no objects",
            short(&cmd.old),
            short(&cmd.new)
        ));
    }
    let mut magic = [0u8; 4];
    pack.file.seek(SeekFrom::Start(pack.offset))?;
    if pack.len < 4 || pack.file.read_exact(&mut magic).is_err() || &magic != b"PACK" {
        return refused("data after the ref commands is not a pack".into());
    }

    let tmp = tempfile::Builder::new()
        .prefix("push-")
        .tempdir_in(tmp_root)?;
    let dir = tmp.path();
    let sha256 = cmd.new.len() == 64;
    let oid_len = if sha256 { 32 } else { 20 };
    let mut init = git(dir);
    init.args(["init", "--bare", "-q"]);
    if sha256 {
        init.arg("--object-format=sha256");
    }
    if !init.arg(".").status()?.success() {
        return Err(InspectError::Internal("git init failed".into()));
    }

    // index-pack resolves every delta from the pack alone. A thin pack (deltas against objects
    // the server has) fails here; the proxy advertises no-thin so git does not send one.
    index_pack(dir, &mut pack)?;

    // Every object in the pack, with its full (undeltified) size.
    let out = git(dir)
        .args([
            "cat-file",
            "--batch-all-objects",
            "--batch-check=%(objectname) %(objecttype) %(objectsize)",
        ])
        .stderr(Stdio::null())
        .output()?;
    if !out.status.success() {
        return Err(InspectError::Internal(
            "cat-file --batch-all-objects failed".into(),
        ));
    }
    let mut objects: HashMap<String, (String, u64)> = HashMap::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let [oid, kind, size] = line.split(' ').collect::<Vec<_>>()[..] {
            objects.insert(oid.into(), (kind.into(), size.parse().unwrap_or(u64::MAX)));
        }
    }

    let mut odb = Odb::open(dir)?;

    // Commits reachable from the new tip inside the pack. Parents outside the pack are the
    // boundary the client assumed the server has.
    let mut commits: Vec<String> = Vec::new(); // root trees
    let mut found_old = false;
    let mut seen = HashSet::new();
    let mut queue = VecDeque::from([cmd.new.clone()]);
    while let Some(c) = queue.pop_front() {
        if c == cmd.old {
            found_old = true;
            continue;
        }
        if objects.get(&c).is_none_or(|(t, _)| t != "commit") || !seen.insert(c.clone()) {
            continue;
        }
        let Some((_, data)) = odb.get(&c)? else {
            return Err(InspectError::Internal(format!(
                "commit {} unreadable",
                short(&c)
            )));
        };
        let text = String::from_utf8_lossy(&data);
        for line in text.lines().take_while(|l| !l.is_empty()) {
            if let Some(t) = line.strip_prefix("tree ") {
                commits.push(t.to_string());
            } else if let Some(p) = line.strip_prefix("parent ") {
                queue.push_back(p.to_string());
            }
        }
    }

    if !cmd.is_create() && cmd.new != cmd.old {
        if !objects.contains_key(&cmd.new) {
            return refused(format!(
                "cannot prove {} -> {} is a fast-forward: new tip is not in the pack",
                short(&cmd.old),
                short(&cmd.new)
            ));
        }
        if !found_old {
            return refused(format!(
                "not a fast-forward: {} is not an ancestor of {} (force push is not allowed)",
                short(&cmd.old),
                short(&cmd.new)
            ));
        }
    }

    // Walk only trees that are in the pack: anything in the pack at or under
    // .github/workflows is a change there.
    let mut blob_paths: HashMap<String, String> = HashMap::new();
    let mut seen_trees = HashSet::new();
    let mut workflow_tree: Option<String> = None;
    for root in &commits {
        let mut stack = vec![(root.clone(), String::new())];
        while let Some((tree, prefix)) = stack.pop() {
            if !objects.contains_key(&tree) || !seen_trees.insert((tree.clone(), prefix.clone())) {
                continue;
            }
            let Some((_, data)) = odb.get(&tree)? else {
                return Err(InspectError::Internal(format!(
                    "tree {} unreadable",
                    short(&tree)
                )));
            };
            for (mode, name, oid) in parse_tree(&data, oid_len) {
                if !objects.contains_key(&oid) {
                    continue; // unchanged: the server already has it
                }
                let path = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}/{name}")
                };
                let is_tree = mode == "40000";
                if is_workflow_path(&path) {
                    if !is_tree {
                        return refused(format!(
                            "changes under .github/workflows are not allowed ({path})"
                        ));
                    }
                    // A changed workflows tree with no new file is a delete or rename; keep
                    // looking for a file to name.
                    workflow_tree.get_or_insert(path.clone());
                }
                if is_tree {
                    stack.push((oid, path));
                } else {
                    blob_paths.entry(oid).or_insert(path);
                }
            }
        }
    }
    if let Some(path) = workflow_tree {
        return refused(format!(
            "changes under .github/workflows are not allowed ({path})"
        ));
    }

    for (oid, (kind, size)) in &objects {
        if kind == "blob" && *size > max_blob {
            let path = blob_paths
                .get(oid)
                .map_or("(not in any pushed tree)", String::as_str);
            return refused(format!(
                "file {path} is {size} bytes, over the {max_blob} byte limit; put large files in storage"
            ));
        }
    }

    Ok(Inspection {
        objects: objects.len(),
        commits: commits.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_parser_stops_on_junk() {
        let mut t = b"100644 a.txt\0".to_vec();
        t.extend_from_slice(&[0xab; 20]);
        t.extend_from_slice(b"40000 dir\0short");
        let entries = parse_tree(&t, 20);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1, "a.txt");
        assert_eq!(entries[0].2, "ab".repeat(20));
        assert!(parse_tree(b"\0\0 \0", 20).is_empty());
    }

    #[test]
    fn workflow_paths() {
        assert!(is_workflow_path(".github/workflows"));
        assert!(is_workflow_path(".github/workflows/ci.yml"));
        assert!(!is_workflow_path(".github/CODEOWNERS"));
        assert!(!is_workflow_path(".github/workflowsx"));
    }
}
