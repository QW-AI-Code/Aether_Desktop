//! پروکسی سیستمی ویندوز — معادل کاربردیِ `VpnService.establish()` اندروید.
//!
//! ریشهٔ باگ «کانکت می‌شود ولی هیچ سایتی باز نمی‌شود»: نسخهٔ قبلی دسکتاپ
//! هیچ مسیر داده‌ای بین سیستم و SOCKS5 موتور برقرار نمی‌کرد (Wintun فقط
//! ساخته می‌شد؛ نه مسیریابی داشت و نه رله). حالا هنگام اتصال:
//!   ۱. پل محلی HTTP↔SOCKS5 (`share.rs`) روی 127.0.0.1:10811 بالا می‌آید،
//!   ۲. پروکسی سیستمی ویندوز (WinINET — همان که Edge/Chrome/Firefox
//!      «system proxy» می‌خوانند) به آن پل تنظیم می‌شود،
//!   ۳. هنگام قطع، تنظیم برگردانده می‌شود.
//! این کار به دسترسی Administrator نیاز ندارد (HKCU) و همان نقش «کل
//! ترافیک از تونل برود» اندروید را روی ویندوز بازی می‌کند.
//!
//! ⚠ محدودیت ذاتی که ریشهٔ نشتی WebRTC بود: پروکسی WinINET **فقط TCP** را
//! می‌گیرد. هر سوکت UDP خامی (WebRTC/STUN، QUIC، بازی‌ها) از کنارش رد
//! می‌شود. جبرانش در `leakguard.rs` است و اعلام «متصل» دیگر به‌تنهایی معنی
//! «بدون نشتی» نمی‌دهد؛ خودآزما آن را جداگانه اثبات می‌کند.
//!
//! v1.2.0: رشتهٔ پروکسی به شکل «به‌ازای پروتکل» نوشته می‌شود و یک ورودی
//! `socks=` هم دارد. مرورگرهای کرومیوم همین ورودی را برمی‌دارند و با SOCKS5
//! نامِ مقصد را هم داخل تونل حل می‌کنند (بدون نشت DNS).

use crate::log::DiagnosticsLog;
use parking_lot::Mutex;
use std::process::Command;
use std::sync::OnceLock;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
const BACKUP_KEY: &str = r"HKCU\Software\Aether\ProxyBackup";
/// مقصدهایی که هرگز نباید از پروکسی بروند (شبکهٔ محلی و خود لوپ‌بک).
///
/// 1.6.0 (same version, port of mobile #117 "system apps in per-app bypass"):
/// public Wi-Fi with a captive portal (hotel, airport, café, university). The
/// Windows "sign in to network" page and the browsers' own portal checks must
/// reach the portal on the PHYSICAL network; through the tunnel they fail, because
/// the portal blocks everything until the login is done. So the bypass now also
/// covers the whole private 172.16.0.0/12 range (it used to stop at 172.16.*,
/// although portals commonly sit at 172.17-172.31), link-local 169.254.0.0/16, and
/// the fixed plain-HTTP connectivity-check hosts of Windows (NCSI), Firefox, Chrome
/// and Apple, plus neverssl.com, which people open to trigger the portal. Only
/// these exact hosts - never a wildcard of a content domain such as gstatic.com.
const BYPASS: &str = concat!(
    "localhost;127.*;10.*;",
    "172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;",
    "172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;",
    "192.168.*;169.254.*;",
    "www.msftconnecttest.com;ipv6.msftconnecttest.com;www.msftncsi.com;",
    "detectportal.firefox.com;connectivitycheck.gstatic.com;captive.apple.com;",
    "neverssl.com;www.neverssl.com;",
    "<local>"
);
#[derive(Clone, Debug)]
struct SavedProxy {
    server: Option<String>,
    override_list: Option<String>,
    enable: Option<String>,
    auto_config: Option<String>,
}

fn saved_proxy() -> &'static Mutex<Option<SavedProxy>> {
    static CELL: OnceLock<Mutex<Option<SavedProxy>>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(None))
}

/// فعال‌سازی پروکسی سیستمی روی پل محلی. `true` یعنی ثبت شد.
pub fn enable(http_port: u16, socks_port: u16) -> bool {
    // Snapshot every value we touch exactly once. Disabling ProxyEnable is not
    // restoration: it destroys the user's previous proxy/PAC configuration.
    let mut saved = saved_proxy().lock();
    if saved.is_none() {
        *saved = Some(SavedProxy {
            server: reg_read("ProxyServer"),
            override_list: reg_read("ProxyOverride"),
            enable: reg_read("ProxyEnable"),
            auto_config: reg_read("AutoConfigURL"),
        });
    }
    if let Some(previous) = saved.as_ref() {
        let _ = reg(&["add", BACKUP_KEY, "/f"]);
        backup_write("ProxyServer", previous.server.as_deref());
        backup_write("ProxyOverride", previous.override_list.as_deref());
        backup_write("ProxyEnable", previous.enable.as_deref());
        backup_write("AutoConfigURL", previous.auto_config.as_deref());
        backup_write("AetherActive", Some("REG_DWORD\t1"));
    }
    drop(saved);
    let server = proxy_string(http_port, socks_port);
    let ok = reg(&[
        "add",
        KEY,
        "/v",
        "ProxyServer",
        "/t",
        "REG_SZ",
        "/d",
        &server,
        "/f",
    ]) && reg(&[
        "add",
        KEY,
        "/v",
        "ProxyOverride",
        "/t",
        "REG_SZ",
        "/d",
        BYPASS,
        "/f",
    ]) && reg(&[
        "add",
        KEY,
        "/v",
        "ProxyEnable",
        "/t",
        "REG_DWORD",
        "/d",
        "1",
        "/f",
    ]);
    if !ok {
        // Never leave a half-written proxy configuration behind.
        let _ = disable();
        return false;
    }
    broadcast_change();
    if ok {
        DiagnosticsLog::i(
            "sysproxy",
            &format!("System proxy enabled -> {server} (bypass: {BYPASS})"),
        );
    } else {
        DiagnosticsLog::e(
            "sysproxy",
            "Could not write the system proxy registry values.",
        );
    }
    ok
}

/// Recover only an interrupted Aether session. A normal app launch must not
/// disable an unrelated user proxy, PAC, VPN, or enterprise configuration.
pub fn recover_stale() -> bool {
    let has_backup = load_persistent_backup().is_some();
    let points_to_aether = reg_read("ProxyServer")
        .map(|v| v.contains("127.0.0.1:10811"))
        .unwrap_or(false);
    if has_backup || points_to_aether {
        disable()
    } else {
        true
    }
}

/// غیرفعال‌سازی پروکسی سیستمی — در قطع اتصال، خطا و خروج برنامه صدا زده می‌شود.
pub fn disable() -> bool {
    let snapshot = saved_proxy().lock().take().or_else(load_persistent_backup);
    let had_snapshot = snapshot.is_some();
    let ok = match snapshot {
        Some(previous) => {
            // 1.8.0 (same version): four independent values, four `reg.exe`
            // processes; run together they cost one process start instead of four
            // on every disconnect.
            let (server, override_list, enable, auto_config) =
                (previous.server, previous.override_list, previous.enable, previous.auto_config);
            std::thread::scope(|scope| {
                let a = scope.spawn(move || restore_value("ProxyServer", server));
                let b = scope.spawn(move || restore_value("ProxyOverride", override_list));
                let c = scope.spawn(move || restore_value("AutoConfigURL", auto_config));
                let d = scope.spawn(move || restore_value("ProxyEnable", enable));
                [a, b, c, d].into_iter().all(|h| h.join().unwrap_or(false))
            })
        }
        None => {
            // Crash recovery for builds that predate the persistent backup:
            // only touch a proxy that unmistakably points at Aether's bridge.
            let stale = reg_read("ProxyServer")
                .map(|v| v.contains("127.0.0.1:10811"))
                .unwrap_or(false);
            if stale {
                reg(&[
                    "add",
                    KEY,
                    "/v",
                    "ProxyEnable",
                    "/t",
                    "REG_DWORD",
                    "/d",
                    "0",
                    "/f",
                ]) && reg_delete("ProxyServer")
                    && reg_delete("ProxyOverride")
            } else {
                true
            }
        }
    };
    if ok && had_snapshot {
        let _ = reg(&["delete", BACKUP_KEY, "/f"]);
    }
    broadcast_change();
    if ok {
        DiagnosticsLog::i(
            "sysproxy",
            "System proxy settings restored to their pre-Aether state.",
        );
    } else {
        DiagnosticsLog::e(
            "sysproxy",
            "Could not fully restore the pre-Aether system proxy settings.",
        );
    }
    ok
}

/// رشتهٔ پروکسی WinINET به شکل «به‌ازای پروتکل».
/// HTTP/HTTPS از پل HTTP می‌روند و SOCKS5 برای برنامه‌هایی که آن را می‌فهمند.
fn proxy_string(http_port: u16, socks_port: u16) -> String {
    format!("http=127.0.0.1:{http_port};https=127.0.0.1:{http_port};socks=127.0.0.1:{socks_port}")
}

fn backup_write(name: &str, value: Option<&str>) {
    if let Some(value) = value {
        let _ = reg(&[
            "add", BACKUP_KEY, "/v", name, "/t", "REG_SZ", "/d", value, "/f",
        ]);
    }
}

fn load_persistent_backup() -> Option<SavedProxy> {
    if reg_read_backup("AetherActive").is_none() {
        return None;
    }
    Some(SavedProxy {
        server: reg_read_backup("ProxyServer"),
        override_list: reg_read_backup("ProxyOverride"),
        enable: reg_read_backup("ProxyEnable"),
        auto_config: reg_read_backup("AutoConfigURL"),
    })
}

fn reg_read_backup(name: &str) -> Option<String> {
    let output = reg_output(&["query", BACKUP_KEY, "/v", name])?;
    output.lines().find_map(|line| {
        let t = line.trim();
        if !t.starts_with(name) {
            return None;
        }
        let mut p = t[name.len()..].split_whitespace();
        let kind = p.next()?;
        Some(format!("{}\t{}", kind, p.collect::<Vec<_>>().join(" ")))
    })
}

fn reg_read(name: &str) -> Option<String> {
    let output = reg_output(&["query", KEY, "/v", name])?;
    output.lines().find_map(|line| {
        let t = line.trim();
        if !t.starts_with(name) {
            return None;
        }
        let mut parts = t[name.len()..].split_whitespace();
        let kind = parts.next()?;
        let value = parts.collect::<Vec<_>>().join(" ");
        Some(format!("{kind}\t{value}"))
    })
}

fn restore_value(name: &str, encoded: Option<String>) -> bool {
    match encoded {
        Some(raw) => {
            let mut parts = raw.splitn(2, '\t');
            let kind = parts.next().unwrap_or("REG_SZ");
            let value = parts.next().unwrap_or("");
            reg(&["add", KEY, "/v", name, "/t", kind, "/d", value, "/f"])
        }
        None => reg(&["delete", KEY, "/v", name, "/f"]) || reg_missing_ok(),
    }
}

fn reg_missing_ok() -> bool {
    true
}

fn reg_delete(name: &str) -> bool {
    reg(&["delete", KEY, "/v", name, "/f"]) || reg_missing_ok()
}

fn reg_output(args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(
        std::path::Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()))
            .join("System32")
            .join("reg.exe"),
    );
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn reg(args: &[&str]) -> bool {
    let mut cmd = Command::new(
        std::path::Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()))
            .join("System32")
            .join("reg.exe"),
    );
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

/// به WinINET اعلام می‌کند تنظیمات پروکسی عوض شد تا برنامه‌های باز (مرورگرها)
/// بدون ری‌استارت آن را بردارند — بدون این فراخوان، تغییر تا اجرای بعدی
/// برنامه‌ها دیده نمی‌شد.
#[cfg(windows)]
fn broadcast_change() {
    const INTERNET_OPTION_REFRESH: u32 = 37;
    const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;
    #[link(name = "wininet")]
    extern "system" {
        fn InternetSetOptionW(
            hinternet: *mut core::ffi::c_void,
            dwoption: u32,
            lpbuffer: *mut core::ffi::c_void,
            dwbufferlength: u32,
        ) -> i32;
    }
    unsafe {
        InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            std::ptr::null_mut(),
            0,
        );
        InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_REFRESH,
            std::ptr::null_mut(),
            0,
        );
    }
}

#[cfg(not(windows))]
fn broadcast_change() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_string_covers_http_https_and_socks() {
        let s = proxy_string(10811, 10810);
        assert!(s.contains("http=127.0.0.1:10811"));
        assert!(s.contains("https=127.0.0.1:10811"));
        assert!(s.contains("socks=127.0.0.1:10810"));
    }

    /// لوپ‌بک و شبکهٔ محلی هرگز نباید از پروکسی بروند.
    #[test]
    fn bypass_keeps_loopback_and_lan_direct() {
        for needle in ["localhost", "127.*", "<local>"] {
            assert!(BYPASS.contains(needle));
        }
    }

    /// Captive portal (#117 port): the whole RFC 1918 172.16.0.0/12 range,
    /// link-local and the OS / browser connectivity checks go direct, and no
    /// wildcard of a content domain does.
    #[test]
    fn bypass_lets_captive_portal_sign_in_reach_the_physical_network() {
        let entries: Vec<&str> = BYPASS.split(';').collect();
        for octet in 16..=31 {
            let range = format!("172.{octet}.*");
            assert!(entries.contains(&range.as_str()), "{range}");
        }
        for host in [
            "169.254.*",
            "www.msftconnecttest.com",
            "www.msftncsi.com",
            "detectportal.firefox.com",
            "connectivitycheck.gstatic.com",
            "captive.apple.com",
        ] {
            assert!(entries.contains(&host), "{host}");
        }
        assert!(!entries.iter().any(|e| e.contains("gstatic.com") && e.starts_with('*')));
        assert!(entries.iter().all(|e| !e.is_empty()), "no empty entry");
        assert_eq!(entries.last(), Some(&"<local>"));
    }
}
