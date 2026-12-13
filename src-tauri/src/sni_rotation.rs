//! 1.6.0 (ticket #151) — فهرستِ قابل‌ویرایشِ نامِ سرورِ MASQUE (SNI).
//!
//! گزارش‌های داخلِ ایران: MASQUE روی HTTP/2 در بعضی شبکه‌های IPv4 با نامِ
//! پیش‌فرضِ هسته (`www.cloudflare.com`) مختل شده و `chatgpt.com` روی همان خط جواب
//! داده است. پس پیش‌فرض `chatgpt.com` است و کاربر می‌تواند فهرستی — هر نام در یک
//! خط — در «تنظیمات ← اتصال ← نام سرور MASQUE (SNI)» نگه دارد:
//!
//!  * [`prepare`]  — پیش از اتصال، روی همین شبکه یک دست‌دهیِ TLS کوتاه (فقط
//!    ClientHello، بدون هیچ درخواست و داده‌ای) با هر نام به لبهٔ MASQUE زده می‌شود؛
//!    نام‌های مسدود به انتهای فهرست می‌روند و نامی که آخرین بار ترافیکِ واقعی
//!    از آن رد شده اول می‌آید.
//!  * [`engine_env`] — هر اجرای MASQUE / MIM / Gool نامِ فعلی را به‌صورت
//!    `AETHER_MASQUE_SNI` می‌گیرد (همان متغیری که هستهٔ دست‌نخورده می‌خواند).
//!  * [`failed`]   — تلاشِ شکست‌خورده، تلاشِ بعدی را با نامِ بعدی می‌سازد.
//!  * [`verified`] — دروازهٔ هوشمند عبورِ دادهٔ واقعی را دید: نام برای همین شبکه
//!    ذخیره و در رابط نشان داده می‌شود.
//!
//! نامی که در «TLS fingerprint & API ← MASQUE server name» دستی نوشته شده
//! همچنان اول امتحان می‌شود. هسته تغییری نکرده است.

use crate::log::DiagnosticsLog;
use crate::profile::{ConnectionProfile, Protocol};
use parking_lot::Mutex;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TAG: &str = "MasqueSni";
const FILE: &str = "masque_sni_memory.json";
pub const DEFAULT_SNI: &str = "chatgpt.com";
pub const MAX_NAMES: usize = 64;

/// The list a fresh install (and «بازگردانی پیش‌فرض») starts from.
pub const DEFAULTS: [&str; 5] = [
    "chatgpt.com",
    "www.chatgpt.com",
    "chat.openai.com",
    "speed.cloudflare.com",
    "www.speedtest.net",
];

/// «افزودن نام‌های پیشنهادی» — duplicates are dropped on merge.
pub const SUGGESTED: [&str; 27] = [
    "chatgpt.com",
    "www.chatgpt.com",
    "chat.openai.com",
    "ws.chatgpt.com",
    "android.chat.openai.com",
    "tcr9i.chat.openai.com",
    "chess.com",
    "cloudflareinsights.com",
    "grok.com",
    "elsevier.com",
    "app.hubspot.com",
    "ilovepdf.com",
    "tgju.org",
    "hcaptcha.com",
    "github.com",
    "sciencedirect.com",
    "researchgate.net",
    "hyundai.com",
    "verizon.com",
    "scopus.com",
    "sourceforge.net",
    "speedtest.net",
    "npmjs.com",
    "tandfonline.com",
    "speedtest.org",
    "speed.cloudflare.com",
    "www.speedtest.net",
];

/// WARP MASQUE edge (HTTP/2 over TCP 443): the probe handshakes HERE, not with the named site.
const PROBE_EDGES: [&str; 2] = ["162.159.198.1:443", "162.159.198.2:443"];
const PROBE_TIMEOUT: Duration = Duration::from_millis(2_000);
const PREFLIGHT_BUDGET: Duration = Duration::from_millis(4_500);

pub fn default_text() -> String {
    crate::profile::DEFAULT_MASQUE_SNI_LIST.to_string()
}

// ------------------------------------------------------------------ value layer

/// One DNS host name: 1..253 chars, dotted labels of letters/digits/hyphens, not an IP.
pub fn is_valid_name(raw: &str) -> bool {
    let v = raw.trim().to_ascii_lowercase();
    if v.is_empty() || v.len() > 253 || !v.contains('.') {
        return false;
    }
    let labels: Vec<&str> = v.split('.').collect();
    if labels.iter().any(|l| l.is_empty() || l.len() > 63) {
        return false;
    }
    if labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    labels.iter().all(|l| {
        !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

fn tokens(raw: &str) -> Vec<String> {
    raw.split(|c: char| matches!(c, '\n' | '\r' | ',' | ';' | ' ' | '\t'))
        .map(|s| s.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Valid, de-duplicated names in the order typed (at most [`MAX_NAMES`]).
pub fn parse(raw: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    tokens(raw)
        .into_iter()
        .filter(|n| is_valid_name(n) && seen.insert(n.clone()))
        .take(MAX_NAMES)
        .collect()
}

/// The list the connection uses: the user's, or [`DEFAULTS`] when it is empty.
pub fn effective(raw: &str) -> Vec<String> {
    let list = parse(raw);
    if list.is_empty() {
        DEFAULTS.iter().map(|s| s.to_string()).collect()
    } else {
        list
    }
}

/// Canonical stored form (one per line, cleaned). Used by the profile sanitiser.
pub fn normalize(raw: &str) -> String {
    parse(raw).join("\n")
}

/// The advanced single name (if valid) first, then the list.
pub fn configured(p: &ConnectionProfile) -> Vec<String> {
    let mut out = Vec::new();
    let explicit = p.masque_sni.trim().to_ascii_lowercase();
    if is_valid_name(&explicit) {
        out.push(explicit);
    }
    for n in effective(&p.masque_sni_list) {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// remembered → passed → untested → blocked (kept, but last).
pub fn order(
    names: &[String],
    remembered: Option<&str>,
    passed: &HashSet<String>,
    blocked: &HashSet<String>,
) -> Vec<String> {
    let mut base: Vec<String> = Vec::new();
    for n in names {
        if !base.contains(n) {
            base.push(n.clone());
        }
    }
    let head = remembered
        .map(str::to_string)
        .filter(|r| base.contains(r) && !blocked.contains(r));
    let rest: Vec<String> = base.into_iter().filter(|n| Some(n) != head.as_ref()).collect();
    let mut out: Vec<String> = head.into_iter().collect();
    out.extend(rest.iter().filter(|n| passed.contains(*n) && !blocked.contains(*n)).cloned());
    out.extend(rest.iter().filter(|n| !passed.contains(*n) && !blocked.contains(*n)).cloned());
    out.extend(rest.iter().filter(|n| blocked.contains(*n)).cloned());
    out
}

/// MASQUE / MIM / Gool / Smart carry the SNI; WireGuard does not.
pub fn relevant(p: &ConnectionProfile) -> bool {
    p.protocol != Protocol::Wireguard && p.backend.uses_warp()
}

// ------------------------------------------------------------------ runtime

#[derive(Default)]
struct Rotation {
    order: Vec<String>,
    index: usize,
    net_key: String,
    data_dir: Option<PathBuf>,
    /// The name the last engine launch was given (what [`failed`] / [`verified`] refer to).
    last_used: Option<String>,
    verified: Option<String>,
    blocked: Vec<String>,
    passed: Vec<String>,
}

static STATE: Mutex<Option<Rotation>> = parking_lot::const_mutex(None);

fn with<R>(f: impl FnOnce(&mut Rotation) -> R) -> R {
    let mut guard = STATE.lock();
    f(guard.get_or_insert_with(Rotation::default))
}

fn load(dir: &Path) -> HashMap<String, String> {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn store(dir: &Path, key: &str, sni: &str) {
    let mut map = load(dir);
    map.insert(key.to_string(), sni.to_string());
    if let Ok(data) = serde_json::to_vec(&map) {
        let tmp = dir.join(format!("{FILE}.tmp"));
        if std::fs::write(&tmp, data).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(FILE));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verdict {
    Passed,
    Blocked,
    Unknown,
}

fn probe(edge: SocketAddr, name: &str) -> Verdict {
    let tcp = match TcpStream::connect_timeout(&edge, PROBE_TIMEOUT) {
        Ok(s) => s,
        Err(_) => return Verdict::Unknown,
    };
    let _ = tcp.set_read_timeout(Some(PROBE_TIMEOUT));
    let _ = tcp.set_write_timeout(Some(PROBE_TIMEOUT));
    // Handshake only: any certificate is accepted because the question is
    // whether the NETWORK lets a ClientHello with this name complete. Nothing
    // is sent after the handshake; the engine verifies the real gateway itself.
    let connector = match native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
    {
        Ok(c) => c,
        Err(_) => return Verdict::Unknown,
    };
    match connector.connect(name, tcp) {
        Ok(_) => Verdict::Passed,
        Err(native_tls::HandshakeError::Failure(e)) => {
            let msg = e.to_string().to_ascii_lowercase();
            if msg.contains("reset") || msg.contains("closed") || msg.contains("timed out")
                || msg.contains("eof") || msg.contains("aborted")
            {
                Verdict::Blocked
            } else {
                // A TLS alert from the edge is an answer, not a block.
                Verdict::Passed
            }
        }
        Err(native_tls::HandshakeError::WouldBlock(_)) => Verdict::Blocked,
    }
}

fn edge_reachable() -> Option<SocketAddr> {
    // 1.8.0 (same version): every edge at once; the first that answers wins.
    // One after the other cost up to PROBE_TIMEOUT per dead edge.
    let (tx, rx) = std::sync::mpsc::channel();
    let edges: Vec<SocketAddr> = PROBE_EDGES.iter().filter_map(|e| e.parse().ok()).collect();
    let count = edges.len();
    for edge in edges {
        let tx = tx.clone();
        let _ = std::thread::Builder::new()
            .name("aether-sni-edge".into())
            .spawn(move || {
                let ok = TcpStream::connect_timeout(&edge, PROBE_TIMEOUT).is_ok();
                let _ = tx.send(ok.then_some(edge));
            });
    }
    drop(tx);
    let deadline = Instant::now() + PROBE_TIMEOUT + Duration::from_millis(200);
    for _ in 0..count {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(Some(edge)) => return Some(edge),
            Ok(None) => continue,
            Err(_) => break,
        }
    }
    None
}

fn preflight(names: &[String]) -> BTreeMap<String, Verdict> {
    let mut out = BTreeMap::new();
    let started = Instant::now();
    let Some(edge) = edge_reachable() else {
        return out; // the edge itself is unreachable: no verdict on any name
    };
    // 1.8.0: a HARD deadline. `join` waited for every probe however long its
    // handshake took, so the budget below was only checked between joins.
    let (tx, rx) = std::sync::mpsc::channel();
    for n in names.iter().cloned() {
        let tx = tx.clone();
        let _ = std::thread::Builder::new()
            .name("aether-sni-probe".into())
            .spawn(move || {
                let verdict = probe(edge, &n);
                let _ = tx.send((n, verdict));
            });
    }
    drop(tx);
    let deadline = started + PREFLIGHT_BUDGET;
    while out.len() < names.len() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break; // the rest keeps no verdict
        }
        match rx.recv_timeout(left) {
            Ok((n, v)) => {
                out.insert(n, v);
            }
            Err(_) => break,
        }
    }
    out
}

/// Once per connect, off the UI lock (called from the prep thread). Never panics,
/// never takes much longer than [`PREFLIGHT_BUDGET`].
pub fn prepare(p: &ConnectionProfile, data_dir: &Path) {
    let names = configured(p);
    let key = crate::smart_plus::network::current().key;
    let remembered = load(data_dir).get(&key).cloned();
    // 1.8.0 (same version): a name that already carried real traffic on THIS
    // network goes first anyway, so testing every name before each connect only
    // delayed it (2-6 s). The test now runs only on a network without a verified
    // name; a failed attempt still moves to the next name ([`failed`]).
    let known_here = remembered
        .as_deref()
        .map(|r| names.iter().any(|n| n == r))
        .unwrap_or(false);
    let verdicts = if relevant(p) && names.len() > 1 && !known_here {
        preflight(&names)
    } else {
        if known_here {
            DiagnosticsLog::i(TAG, "MASQUE SNI preflight skipped: a verified name is known for this network.");
        }
        BTreeMap::new()
    };
    let passed: HashSet<String> = verdicts
        .iter()
        .filter(|(_, v)| **v == Verdict::Passed)
        .map(|(k, _)| k.clone())
        .collect();
    let blocked: HashSet<String> = verdicts
        .iter()
        .filter(|(_, v)| **v == Verdict::Blocked)
        .map(|(k, _)| k.clone())
        .collect();
    let mut ordered = order(&names, remembered.as_deref(), &passed, &blocked);
    // An explicit advanced name stays authoritative: always first.
    let explicit = p.masque_sni.trim().to_ascii_lowercase();
    if is_valid_name(&explicit) {
        ordered.retain(|n| n != &explicit);
        ordered.insert(0, explicit);
    }
    DiagnosticsLog::i(
        TAG,
        &format!(
            "MASQUE SNI order: {}{}{}",
            ordered.join(", "),
            if blocked.is_empty() {
                String::new()
            } else {
                format!(" | blocked here: {}", blocked.iter().cloned().collect::<Vec<_>>().join(", "))
            },
            remembered
                .as_deref()
                .map(|r| format!(" | last verified here: {r}"))
                .unwrap_or_default()
        ),
    );
    with(|r| {
        r.blocked = ordered.iter().filter(|n| blocked.contains(*n)).cloned().collect();
        r.passed = ordered.iter().filter(|n| passed.contains(*n)).cloned().collect();
        r.order = ordered;
        r.index = 0;
        r.net_key = key;
        r.data_dir = Some(data_dir.to_path_buf());
        r.verified = remembered;
        r.last_used = None;
    });
}

/// `AETHER_MASQUE_SNI` for this launch (empty for WireGuard). Applied by
/// `AetherProcess::start` after the profile's own environment, so it wins.
pub fn engine_env(p: &ConnectionProfile) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    if !relevant(p) {
        return env;
    }
    let sni = with(|r| {
        if r.order.is_empty() {
            r.order = configured(p);
            r.index = 0;
        }
        let sni = r
            .order
            .get(r.index)
            .cloned()
            .unwrap_or_else(|| DEFAULT_SNI.to_string());
        r.last_used = Some(sni.clone());
        sni
    });
    DiagnosticsLog::i(TAG, &format!("MASQUE SNI for this attempt: {sni}"));
    env.insert("AETHER_MASQUE_SNI".to_string(), sni);
    env
}

/// The attempt that used the current name failed: the next launch uses the next one.
pub fn failed() {
    let moved = with(|r| {
        let used = r.last_used.take()?;
        if r.order.len() < 2 || r.order.get(r.index) != Some(&used) {
            return None;
        }
        r.index = (r.index + 1) % r.order.len();
        Some((used, r.order[r.index].clone()))
    });
    if let Some((used, next)) = moved {
        DiagnosticsLog::w(TAG, &format!("MASQUE SNI {used} did not carry traffic - trying {next} next."));
    }
}

/// Real traffic crossed the tunnel: remember the name for this network.
pub fn verified(data_dir: &Path) {
    let done = with(|r| {
        let sni = r.last_used.clone()?;
        let key = if r.net_key.is_empty() {
            crate::smart_plus::network::current().key
        } else {
            r.net_key.clone()
        };
        r.verified = Some(sni.clone());
        Some((key, sni))
    });
    if let Some((key, sni)) = done {
        store(data_dir, &key, &sni);
        DiagnosticsLog::i(TAG, &format!("MASQUE SNI verified with real traffic on this network: {sni}"));
    }
}

/// Settings → Connection status line.
#[tauri::command]
pub fn masque_sni_status(app: tauri::AppHandle) -> serde_json::Value {
    use tauri::Manager;
    let (current, verified, blocked, passed, dir) = with(|r| {
        (
            r.last_used.clone().or_else(|| r.order.get(r.index).cloned()),
            r.verified.clone(),
            r.blocked.clone(),
            r.passed.clone(),
            r.data_dir.clone(),
        )
    });
    // Before the first connect of this run the memory is read from disk.
    let verified = verified.or_else(|| {
        let dir = dir.or_else(|| app.path().app_local_data_dir().ok())?;
        load(&dir).get(&crate::smart_plus::network::current().key).cloned()
    });
    serde_json::json!({
        "current": current,
        "verified": verified,
        "blocked": blocked,
        "passed": passed,
        "defaults": DEFAULTS,
        "suggested": SUGGESTED,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_chatgpt_and_list_cleans_input() {
        assert_eq!(DEFAULTS[0], "chatgpt.com");
        assert_eq!(default_text(), DEFAULTS.join("\n"));
        assert_eq!(ConnectionProfile::default().masque_sni_list, DEFAULTS.join("\n"));
        assert_eq!(effective(""), DEFAULTS.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let list = parse("chatgpt.com\n\n CHATGPT.com \nbad name\n1.2.3.4\nspeed.cloudflare.com.\n-x.com");
        assert_eq!(list, vec!["chatgpt.com".to_string(), "speed.cloudflare.com".to_string()]);
    }

    #[test]
    fn blocked_names_go_last_and_remembered_first() {
        let names: Vec<String> = ["a.com", "b.com", "c.com", "d.com"].iter().map(|s| s.to_string()).collect();
        let passed: HashSet<String> = ["c.com".to_string()].into_iter().collect();
        let blocked: HashSet<String> = ["a.com".to_string()].into_iter().collect();
        assert_eq!(order(&names, Some("d.com"), &passed, &blocked), vec!["d.com", "c.com", "b.com", "a.com"]);
    }

    #[test]
    fn advanced_name_is_tried_first() {
        let mut p = ConnectionProfile::default();
        p.masque_sni = "www.example.org".into();
        assert_eq!(configured(&p)[0], "www.example.org");
        assert!(configured(&p).contains(&"chatgpt.com".to_string()));
    }
}
