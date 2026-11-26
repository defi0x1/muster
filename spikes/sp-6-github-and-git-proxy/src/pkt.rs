//! pkt-line framing, the receive-pack request header (ref commands), and the
//! two small rewrites the proxy needs: adding a capability to the ref
//! advertisement and building a report-status rejection.

use std::fmt;

/// Largest pkt-line, including the 4-byte length.
pub const MAX_PKT: usize = 65520;
pub const FLUSH: &[u8] = b"0000";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pkt<'a> {
    Flush,
    Delim,
    ResponseEnd,
    Data(&'a [u8]),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Truncated,
    BadLength,
    BadCommand(String),
    PushCert,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Truncated => write!(f, "request ends inside a pkt-line"),
            ParseError::BadLength => write!(f, "bad pkt-line length"),
            ParseError::BadCommand(s) => write!(f, "bad ref command: {s}"),
            ParseError::PushCert => write!(f, "signed pushes (push-cert) are not supported"),
        }
    }
}

/// Reads one pkt-line from the start of `buf`; returns it and the bytes consumed.
pub fn read_pkt(buf: &[u8]) -> Result<(Pkt<'_>, usize), ParseError> {
    if buf.len() < 4 {
        return Err(ParseError::Truncated);
    }
    if !buf[..4].iter().all(u8::is_ascii_hexdigit) {
        return Err(ParseError::BadLength);
    }
    // Four hex digits always fit; from_utf8 cannot fail after the check above.
    let len = usize::from_str_radix(std::str::from_utf8(&buf[..4]).unwrap(), 16).unwrap();
    match len {
        0 => Ok((Pkt::Flush, 4)),
        1 => Ok((Pkt::Delim, 4)),
        2 => Ok((Pkt::ResponseEnd, 4)),
        3 => Err(ParseError::BadLength),
        n if n > MAX_PKT => Err(ParseError::BadLength),
        n if buf.len() < n => Err(ParseError::Truncated),
        n => Ok((Pkt::Data(&buf[4..n]), n)),
    }
}

pub fn encode(data: &[u8]) -> Vec<u8> {
    assert!(data.len() + 4 <= MAX_PKT, "pkt-line too long");
    let mut out = format!("{:04x}", data.len() + 4).into_bytes();
    out.extend_from_slice(data);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub old: String,
    pub new: String,
    pub refname: String,
}

fn is_zero(oid: &str) -> bool {
    oid.bytes().all(|b| b == b'0')
}

impl Command {
    pub fn is_delete(&self) -> bool {
        is_zero(&self.new)
    }
    pub fn is_create(&self) -> bool {
        is_zero(&self.old)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PushRequest {
    pub commands: Vec<Command>,
    pub caps: Vec<String>,
    pub shallow: Vec<String>,
    pub push_options: Vec<String>,
    /// Offset of the pack (or end of input) after the command list and push options.
    pub pack_offset: usize,
}

impl PushRequest {
    pub fn has_cap(&self, cap: &str) -> bool {
        self.caps.iter().any(|c| c == cap)
    }
}

fn valid_oid(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_ref(s: &str) -> bool {
    s.starts_with("refs/") && s.len() < 1024 && s.bytes().all(|b| b > 0x20 && b != 0x7f)
}

/// Parses the start of a git-receive-pack request body:
/// `[shallow <oid>]* <old> <new> <ref>\0<caps> (<old> <new> <ref>)* flush [push-option* flush] PACK...`
/// A body of just a flush-pkt (git's auth probe for large pushes) gives zero commands.
pub fn parse_push(buf: &[u8]) -> Result<PushRequest, ParseError> {
    let mut req = PushRequest::default();
    let mut pos = 0;
    loop {
        let (pkt, n) = read_pkt(&buf[pos..])?;
        pos += n;
        let data = match pkt {
            Pkt::Flush => break,
            Pkt::Data(d) => d,
            _ => return Err(ParseError::BadCommand("unexpected special packet".into())),
        };
        let line = data.strip_suffix(b"\n").unwrap_or(data);
        if line.starts_with(b"push-cert") {
            return Err(ParseError::PushCert);
        }
        if let Some(oid) = line.strip_prefix(b"shallow ") {
            let oid = std::str::from_utf8(oid).map_err(|_| ParseError::BadCommand("shallow oid".into()))?;
            if !valid_oid(oid) || !req.commands.is_empty() {
                return Err(ParseError::BadCommand("bad shallow line".into()));
            }
            req.shallow.push(oid.to_string());
            continue;
        }
        let (cmd, caps) = match line.iter().position(|&b| b == 0) {
            Some(i) => (&line[..i], Some(&line[i + 1..])),
            None => (line, None),
        };
        if let Some(caps) = caps {
            if !req.commands.is_empty() {
                return Err(ParseError::BadCommand("capabilities after the first command".into()));
            }
            let caps = std::str::from_utf8(caps).map_err(|_| ParseError::BadCommand("capabilities not utf-8".into()))?;
            req.caps = caps.split(' ').filter(|c| !c.is_empty()).map(str::to_string).collect();
        }
        let cmd = std::str::from_utf8(cmd).map_err(|_| ParseError::BadCommand("not utf-8".into()))?;
        let mut parts = cmd.splitn(3, ' ');
        let (old, new, refname) = match (parts.next(), parts.next(), parts.next()) {
            (Some(o), Some(n), Some(r)) => (o, n, r),
            _ => return Err(ParseError::BadCommand("expected `old new ref`".into())),
        };
        if !valid_oid(old) || !valid_oid(new) || old.len() != new.len() {
            return Err(ParseError::BadCommand("bad object id".into()));
        }
        if !valid_ref(refname) {
            return Err(ParseError::BadCommand("bad ref name".into()));
        }
        req.commands.push(Command { old: old.into(), new: new.into(), refname: refname.into() });
    }
    if req.has_cap("push-options") {
        loop {
            let (pkt, n) = read_pkt(&buf[pos..])?;
            pos += n;
            match pkt {
                Pkt::Flush => break,
                Pkt::Data(d) => req.push_options.push(String::from_utf8_lossy(d.strip_suffix(b"\n").unwrap_or(d)).into_owned()),
                _ => return Err(ParseError::BadCommand("unexpected packet in push options".into())),
            }
        }
    }
    req.pack_offset = pos;
    Ok(req)
}

/// Adds `cap` to the capability list on the first ref line of a smart-HTTP
/// ref advertisement (`# service=...` pkt, flush, first ref with `\0caps`).
pub fn add_capability(adv: &[u8], cap: &str) -> Result<Vec<u8>, ParseError> {
    let mut out = Vec::with_capacity(adv.len() + cap.len() + 1);
    let mut pos = 0;
    let mut done = false;
    while pos < adv.len() {
        let (pkt, n) = read_pkt(&adv[pos..])?;
        match pkt {
            Pkt::Data(d) if !done && d.contains(&0) => {
                let body = d.strip_suffix(b"\n").unwrap_or(d);
                let caps_start = body.iter().position(|&b| b == 0).unwrap() + 1;
                let has = body[caps_start..].split(|&b| b == b' ').any(|c| c == cap.as_bytes());
                let mut line = body.to_vec();
                if !has {
                    if line.len() > caps_start {
                        line.push(b' ');
                    }
                    line.extend_from_slice(cap.as_bytes());
                }
                line.push(b'\n');
                out.extend_from_slice(&encode(&line));
                done = true;
            }
            _ => out.extend_from_slice(&adv[pos..pos + n]),
        }
        pos += n;
    }
    Ok(out)
}

/// Builds a receive-pack response that refuses every command, so `git push`
/// prints `! [remote rejected] <ref> (<reason>)` for each ref. `reasons[i]`
/// is the reason for `commands[i]`; refs without one were refused because
/// another ref in the same push was. With no commands, the reason goes into
/// the unpack status instead.
pub fn rejection(caps: &[String], commands: &[Command], reasons: &[Option<String>], summary: &str) -> Vec<u8> {
    let clean = |s: &str| s.replace(['\n', '\r', '\0'], " ");
    let mut inner = Vec::new();
    if commands.is_empty() {
        inner.extend(encode(format!("unpack {}\n", clean(summary)).as_bytes()));
    } else {
        inner.extend(encode(b"unpack ok\n"));
        for (i, c) in commands.iter().enumerate() {
            let reason = reasons
                .get(i)
                .cloned()
                .flatten()
                .unwrap_or_else(|| "another ref in this push was refused".into());
            inner.extend(encode(format!("ng {} {}\n", c.refname, clean(&reason)).as_bytes()));
        }
    }
    inner.extend_from_slice(FLUSH);

    let has = |c: &str| caps.iter().any(|x| x == c);
    let chunk = if has("side-band-64k") {
        MAX_PKT - 5
    } else if has("side-band") {
        1000 - 5
    } else {
        return inner;
    };
    let mut out = Vec::new();
    let mut msg = vec![2u8];
    msg.extend_from_slice(format!("muster git-proxy: push refused: {}\n", clean(summary)).as_bytes());
    out.extend(encode(&msg));
    for part in inner.chunks(chunk) {
        let mut p = vec![1u8];
        p.extend_from_slice(part);
        out.extend(encode(&p));
    }
    out.extend_from_slice(FLUSH);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const A: &str = "1111111111111111111111111111111111111111";
    const B: &str = "2222222222222222222222222222222222222222";

    fn request(cmds: &[(String, String, String)], caps: &str, opts: &[String], pack: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, (o, n, r)) in cmds.iter().enumerate() {
            let line = if i == 0 { format!("{o} {n} {r}\0{caps}\n") } else { format!("{o} {n} {r}\n") };
            out.extend(encode(line.as_bytes()));
        }
        out.extend_from_slice(FLUSH);
        if !opts.is_empty() {
            for o in opts {
                out.extend(encode(format!("{o}\n").as_bytes()));
            }
            out.extend_from_slice(FLUSH);
        }
        out.extend_from_slice(pack);
        out
    }

    #[test]
    fn parses_a_real_shaped_request() {
        let body = request(
            &[(A.into(), B.into(), "refs/heads/muster/t1".into())],
            "report-status side-band-64k agent=git/2.56",
            &[],
            b"PACKxyz",
        );
        let req = parse_push(&body).unwrap();
        assert_eq!(req.commands[0].refname, "refs/heads/muster/t1");
        assert!(req.has_cap("side-band-64k"));
        assert_eq!(&body[req.pack_offset..], b"PACKxyz");
    }

    #[test]
    fn probe_is_empty() {
        let req = parse_push(b"0000").unwrap();
        assert!(req.commands.is_empty());
        assert_eq!(req.pack_offset, 4);
    }

    #[test]
    fn adds_no_thin() {
        let mut adv = encode(b"# service=git-receive-pack\n");
        adv.extend_from_slice(FLUSH);
        adv.extend(encode(format!("{A} refs/heads/main\0report-status delete-refs\n").as_bytes()));
        adv.extend_from_slice(FLUSH);
        let out = add_capability(&adv, "no-thin").unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("report-status delete-refs no-thin\n"), "{text}");
        assert_eq!(add_capability(&out, "no-thin").unwrap(), out);
    }

    fn oid() -> impl Strategy<Value = String> {
        "[0-9a-f]{40}"
    }
    fn refname() -> impl Strategy<Value = String> {
        "refs/(heads|tags)/[a-z0-9/_.-]{1,40}"
    }

    proptest! {
        // The parser sees raw worker bytes: it must never panic.
        #[test]
        fn never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let _ = parse_push(&bytes);
            let _ = add_capability(&bytes, "no-thin");
        }

        // Valid-looking pkt-line framing with junk inside must not panic either.
        #[test]
        fn never_panics_framed(lines in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..80), 0..6)) {
            let mut body = Vec::new();
            for l in &lines { body.extend(encode(l)); }
            body.extend_from_slice(FLUSH);
            let _ = parse_push(&body);
        }

        #[test]
        fn roundtrip(cmds in proptest::collection::vec((oid(), oid(), refname()), 1..5),
                     opts in proptest::collection::vec("[a-z=]{1,10}", 0..3),
                     pack in proptest::collection::vec(any::<u8>(), 0..64)) {
            let caps = if opts.is_empty() { "report-status" } else { "report-status push-options" };
            let body = request(&cmds, caps, &opts, &pack);
            let req = parse_push(&body).unwrap();
            prop_assert_eq!(req.commands.len(), cmds.len());
            for (c, (o, n, r)) in req.commands.iter().zip(&cmds) {
                prop_assert_eq!((&c.old, &c.new, &c.refname), (o, n, r));
            }
            prop_assert_eq!(&req.push_options, &opts);
            prop_assert_eq!(&body[req.pack_offset..], &pack[..]);
        }

        // Every prefix of a valid request is either an error or a correct parse, never a panic.
        #[test]
        fn truncation(cmds in proptest::collection::vec((oid(), oid(), refname()), 1..3), cut in 0usize..400) {
            let body = request(&cmds, "report-status", &[], b"");
            let cut = cut.min(body.len());
            let _ = parse_push(&body[..cut]);
        }
    }
}
