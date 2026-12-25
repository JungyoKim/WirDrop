//! 문제를 알릴 때 붙일 로그 (메뉴의 "로그 모으기"): 로그에서 사람과 파일을 알아볼 수 있는 것을 가리고
//! 압축 파일 하나로 바탕 화면에 둡니다. 어디에도 보내지 않습니다: 보낼지는 사용자가 열어 보고
//! 정합니다.
//!
//! 가린 것은 같은 것마다 같은 번호를 받으므로(<device-2>, <mac-1>), 무엇이 무엇과 이야기했는지는
//! 그대로 읽힙니다. 무엇인지 모르는 것은 가리는 쪽을 고릅니다: 따옴표 안의 글은 아는 것만 두고, 우리
//! 폴더 밖의 경로는 줄 끝까지 지웁니다. Apple ID 폴더의 것(세션, 토큰, 연락처 해시, appleid.log)은
//! 아예 넣지 않습니다.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::{fs, io};

use regex::{Captures, Regex};

use crate::settings::Settings;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

/// 말하는 글이 통째로 요청이나 설정, 누른 버튼의 인자인 줄: 그 앞까지만 둡니다.
static REST_IS_PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(/Ask(?: offers| answered \d+| refused[^":{]*)?|pressed: [a-z]*|notification: [a-z]*|change: \w+|EngineConfig|ignoring a message I can't read|can't be read as)[ :({"].*$"#,
    )
});
/// 기기의 이름이 나오는 자리들. 첫 묶음이 이름입니다.
static NAMES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?:ready|receiving) as (.+?) (?:\(Apple IDs|on \[)",
        r"AWDL up: (.+?) on channel",
        r"request \d+ from (.+?) \((?:own:|[^()]*\) to account)",
        r"received \d+ file\(s\) from (.+)$",
        r"job \d+: (?:\d+ file\(s\)|a link) to (.+)$",
        r"sending (?:\d+ file\(s\)|a link) to (.+?) \(\[",
        r"send \d+ to (.+?)(?: \(\[|: )",
        r"engine: (.+?) is heard again",
        r"engine: (.+?) has been quiet for",
        r"/Discover \[[^\]]*\]:\d+: (.+?) knows us",
        r"airdrop: found (.+?) \(",
        r"AWDL peer \S+ is (.+?), found by knocking",
        r"airdrop: (.+?) unlisted: ",
        r"(?:add )?peer (?:[0-9a-f]{2}:){5}[0-9a-f]{2} \((.+?)\)(?::|$)",
    ]
    .iter()
    .map(|p| re(p))
    .collect()
});
static QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r#""(?:[^"\\]|\\.)*""#));
/// 따옴표 안에 있어도 되는 것: HTTP의 첫 줄, 우리 어댑터, 켬과 끔, 짧은 숫자.
static QUOTED_OK: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"^"(?:HTTP/1\.1 \d+[A-Za-z ]*|(?:GET|POST) /\w* HTTP/1\.1|Realtek RTL\w+ \([\w ]+\)|TP-Link Archer [\w ]+|on|off|-|\d{1,3}|iPhone|iPad|Mac|WinUsb[^"]{0,12}|RtlWlanu?|)"$"#,
    )
});
/// 보내기가 실패한 까닭.
static REASON: LazyLock<Regex> = LazyLock::new(|| re(r#"reason: "((?:[^"\\]|\\.)*)""#));
/// 파일 이름을 말하는 까닭들 (owly-airdrop의 문구).
const NAMES_A_FILE: [&str; 3] = [" has a name ", " has no UTF-8 file name", " is too large for a"];
static PATH: LazyLock<Regex> = LazyLock::new(|| re(r#"(?:\\\\\?\\)?(?:\b[A-Za-z]:(?:\\|/)|\\\\[^\\\s])[^\r\n]*"#));
static OS_ERROR: LazyLock<Regex> = LazyLock::new(|| re(r"\(os error \d+\)"));
static URL: LazyLock<Regex> = LazyLock::new(|| re(r"\b[a-zA-Z][a-zA-Z0-9+.-]*://[^\s)]+"));
static EMAIL: LazyLock<Regex> = LazyLock::new(|| re(r"[\w.+%-]+@[\w-]+(?:\.[\w-]+)+"));
static PHONE: LazyLock<Regex> = LazyLock::new(|| re(r"\+\d[\d ()-]{6,}\d|\b0\d{1,3}-\d{3,4}-\d{4}\b|\b0\d{8,11}\b"));
static UUID: LazyLock<Regex> = LazyLock::new(|| re(r"\b[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}\b"));
static MAC: LazyLock<Regex> = LazyLock::new(|| re(r"\b[0-9a-fA-F]{2}(?::[0-9a-fA-F]{2}){5}\b"));
static IPV6: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:[0-9a-fA-F]{1,4}:){1,7}(?::?[0-9a-fA-F]{1,4}(?::[0-9a-fA-F]{1,4}){0,6}|:)"));
static IPV4: LazyLock<Regex> = LazyLock::new(|| re(r"\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b"));
/// 거꾸로 적은 주소 (mDNS가 이름을 찾을 때).
static ARPA: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:[0-9a-fA-F]{1,3}\.){4,}(ip6|in-addr)\.arpa\b"));
/// mDNS의 서비스 이름 앞에 붙는 기기의 것, 그리고 우리 서비스 ID.
static INSTANCE: LazyLock<Regex> = LazyLock::new(|| re(r"[^\s,\[\]_.]+(\._[\w-]+\._(?:tcp|udp)\b)"));
static HOST: LazyLock<Regex> = LazyLock::new(|| re(r"[^\s,\[\]._]+\.local\b"));
static HEX: LazyLock<Regex> = LazyLock::new(|| re(r"\b[0-9a-fA-F]{12,}\b"));
static SERVICE: LazyLock<Regex> = LazyLock::new(|| re(r"\(service [^)]+\)"));

/// 가리며 붙인 번호들.
#[derive(Default)]
struct Mask {
    /// 기기 이름, 긴 것부터.
    names: Vec<String>,
    tags: HashMap<String, String>,
    counts: HashMap<&'static str, usize>,
}

impl Mask {
    fn tag(&mut self, kind: &'static str, what: &str) -> String {
        if let Some(t) = self.tags.get(what) {
            return t.clone();
        }
        let n = self.counts.entry(kind).or_default();
        *n += 1;
        let t = format!("<{kind}-{n}>");
        self.tags.insert(what.to_string(), t.clone());
        t
    }

    fn name(&mut self, name: &str) {
        let name = name.trim();
        // 기기의 처음 이름 그대로면 누구인지 알 수 없으므로 둡니다. 이름을 모르는 기기는 주소로
        // 불리는데, 그것은 주소로 가립니다.
        let plain = matches!(name, "" | "-" | "iPhone" | "iPad" | "Mac" | "Unknown") || name.starts_with('<') || MAC.is_match(name);
        if !plain && !self.names.iter().any(|n| n == name) {
            self.names.push(name.to_string());
            self.names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        }
    }

    /// 로그에서 기기 이름들을 모읍니다 (가리기 전에 모든 로그를 한 번 훑습니다).
    fn learn(&mut self, line: &str) {
        for r in NAMES.iter() {
            if let Some(c) = r.captures(line) {
                self.name(&c[1]);
            }
        }
    }

    fn replace(&mut self, r: &Regex, line: &str, kind: &'static str) -> String {
        r.replace_all(line, |c: &Captures| self.tag(kind, &c[0].to_ascii_lowercase()))
            .into_owned()
    }

    fn line(&mut self, line: &str) -> String {
        // 시각(여기도 콜론이 있습니다)은 그대로.
        let (at, rest) = match line.split_once(' ') {
            Some((at, rest)) if at.len() >= 20 && at.ends_with('Z') && at.as_bytes()[4] == b'-' => (at, rest),
            _ => ("", line),
        };
        let mut s = REST_IS_PRIVATE.replace(rest, "$1 …").into_owned();
        // 우리 폴더들은 경로를 알아볼 수 있게 이름만 바꿉니다.
        for (dir, short) in own_folders() {
            s = shorten(&s, dir, short);
        }
        s = PATH
            .replace_all(&s, |c: &Captures| {
                let errors: Vec<&str> = OS_ERROR.find_iter(&c[0]).map(|m| m.as_str()).collect();
                format!("<path> {}", errors.join(" ")).trim_end().to_string()
            })
            .into_owned();
        for i in 0..self.names.len() {
            let name = self.names[i].clone();
            if s.contains(&name) {
                let tag = self.tag("device", &name);
                s = s.replace(&name, &tag);
            }
        }
        // 까닭은 따옴표를 벗겨 남깁니다. 파일 이름을 말하는 것은 두어서 아래에서 가려집니다.
        s = REASON
            .replace_all(&s, |c: &Captures| {
                if NAMES_A_FILE.iter().any(|mark| c[1].contains(mark)) {
                    c[0].to_string()
                } else {
                    format!("reason: {}", &c[1])
                }
            })
            .into_owned();
        s = QUOTED
            .replace_all(&s, |c: &Captures| {
                if QUOTED_OK.is_match(&c[0]) || c[0][1..].starts_with("<device-") {
                    c[0].to_string()
                } else {
                    "\"…\"".into()
                }
            })
            .into_owned();
        s = URL.replace_all(&s, "<link>").into_owned();
        s = EMAIL.replace_all(&s, "<email>").into_owned();
        s = PHONE.replace_all(&s, "<phone>").into_owned();
        s = SERVICE.replace_all(&s, "(service …)").into_owned();
        s = ARPA.replace_all(&s, "<ip>.$1.arpa").into_owned();
        s = INSTANCE.replace_all(&s, "<service>$1").into_owned();
        s = HOST.replace_all(&s, "<host>.local").into_owned();
        s = self.replace(&UUID, &s, "id");
        s = MAC
            .replace_all(&s, |c: &Captures| {
                if c[0].eq_ignore_ascii_case("ff:ff:ff:ff:ff:ff") {
                    c[0].to_string()
                } else {
                    self.tag("mac", &c[0].to_ascii_lowercase())
                }
            })
            .into_owned();
        s = IPV6
            .replace_all(&s, |c: &Captures| {
                let ip = c[0].to_ascii_lowercase();
                // 링크 주소는 MAC에서 나옵니다: 같은 기기의 MAC과 같은 번호로 읽히게 합니다.
                // 주소가 아닌 것도 닮았습니다: USB의 제품 번호(0bda:8912), 127.0.0.1:47000.
                match ip.parse() {
                    Err(_) => c[0].to_string(),
                    Ok(addr) => match mac_of(addr) {
                        Some(mac) => self.tag("mac", &mac).replace("<mac", "<ip-of-mac"),
                        None => self.tag("ip", &ip),
                    },
                }
            })
            .into_owned();
        s = IPV4
            .replace_all(&s, |c: &Captures| {
                if c[0].starts_with("127.") || c[0].starts_with("0.") {
                    c[0].to_string()
                } else {
                    self.tag("ip", &c[0])
                }
            })
            .into_owned();
        s = self.replace(&HEX, &s, "id");
        if at.is_empty() { s } else { format!("{at} {s}") }
    }
}

/// 링크 로컬 주소를 만든 MAC (EUI-64). AWDL의 주소는 모두 이렇습니다.
fn mac_of(ip: std::net::Ipv6Addr) -> Option<String> {
    let o = ip.octets();
    (o[0] == 0xfe && o[1] == 0x80 && o[11] == 0xff && o[12] == 0xfe).then(|| {
        [o[8] ^ 2, o[9], o[10], o[13], o[14], o[15]]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(":")
    })
}

/// 우리 폴더 dir을 short로 줄입니다. 그 안의 아는 폴더까지만: 다른 것이 이어지면 (받은 파일일 수도
/// 있습니다) 그대로 두어 경로로 가려지게 합니다.
fn shorten(s: &str, dir: &str, short: &str) -> String {
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:\\{1,2}(?:apple-ids?|\d{1,3}|identity|logs|cache|settings\.json))*"));
    let mut out = s.to_string();
    for dir in [dir.to_string(), dir.replace('\\', "\\\\")] {
        let (mut done, mut left) = (String::new(), out.as_str());
        while let Some(at) = left.find(&dir) {
            let after = &left[at + dir.len()..];
            let known = KNOWN.find(after).map_or("", |m| m.as_str());
            let rest = &after[known.len()..];
            let ends = match rest.chars().next() {
                None => true,
                Some(' ') => !rest.contains('\\'),
                Some(c) => !(c.is_alphanumeric() || "\\/-_.".contains(c)),
            };
            done.push_str(&left[..at]);
            done.push_str(if ends { short } else { &dir });
            done.push_str(known);
            left = rest;
        }
        done.push_str(left);
        out = done;
    }
    out
}

/// 가려도 뜻이 남아야 하는 우리 폴더들과 그 이름.
fn own_folders() -> &'static [(String, &'static str)] {
    static DIRS: LazyLock<Vec<(String, &str)>> = LazyLock::new(|| {
        let app = crate::paths::exe();
        [
            (crate::paths::data_dir(), "%WIRDROP%"),
            (app.parent().map(Path::to_path_buf).unwrap_or_default(), "%APP%"),
            (PathBuf::from(r"C:\Program Files\WirDrop"), "%APP%"),
        ]
        .into_iter()
        .map(|(d, short)| (d.display().to_string(), short))
        .filter(|(d, _)| d.len() > 3)
        .collect()
    });
    &DIRS
}

/// 로그들을 가려 dir에 씁니다.
fn write_masked(logs: &Path, dir: &Path, settings: &Settings) -> io::Result<usize> {
    let mut texts = Vec::new();
    for e in fs::read_dir(logs)?.flatten() {
        let path = e.path();
        if path.extension().is_some_and(|x| x == "log")
            && let Ok(bytes) = fs::read(&path)
        {
            texts.push((e.file_name(), String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    let mut mask = Mask::default();
    mask.name(&settings.device_name);
    for p in &settings.people {
        mask.name(&p.name);
        p.devices.iter().for_each(|d| mask.name(d));
    }
    settings.recent.iter().for_each(|r| mask.name(&r.name));
    for (_, text) in &texts {
        text.lines().for_each(|l| mask.learn(l));
    }
    for (name, text) in &texts {
        let mut out = String::with_capacity(text.len());
        for l in text.lines() {
            out.push_str(&mask.line(l));
            out.push('\n');
        }
        fs::write(dir.join(name), out)?;
    }
    Ok(texts.len())
}

/// 로그를 모아 바탕 화면에 압축 파일로 둡니다. about은 함께 넣을 상태 몇 줄입니다.
pub fn collect(settings: &Settings, about: &str) -> io::Result<PathBuf> {
    let work = tempfile::Builder::new().prefix("wirdrop-logs").tempdir()?;
    let n = write_masked(&crate::paths::data_dir().join("logs"), work.path(), settings)?;
    fs::write(work.path().join("about.txt"), about)?;
    let out = pack(work.path(), &crate::paths::desktop())?;
    tracing::info!("{n} logs gathered");
    Ok(out)
}

/// dir의 파일들을 to의 새 압축 파일로. Windows에 있는 tar가 만듭니다. tar는 시스템 언어의 코드
/// 페이지에 없는 글자가 든 경로를 못 열므로 (영어 Windows의 한글 사용자 이름) 경로를 넘기지 않습니다:
/// dir에서 돌고, 여기서 연 파일로 내보냅니다.
fn pack(dir: &Path, to: &Path) -> io::Result<PathBuf> {
    let name = |i: u32| {
        if i == 1 {
            "WirDrop-logs.zip".to_string()
        } else {
            format!("WirDrop-logs-{i}.zip")
        }
    };
    let out = (1..100)
        .map(|i| to.join(name(i)))
        .find(|p| !p.exists())
        .ok_or_else(|| io::Error::other(format!("{} is full of logs", to.display())))?;
    let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let done = crate::win::hidden(&system.join(r"System32\tar.exe").display().to_string())
        .args(["--format=zip", "-c", "-f", "-", "."])
        .current_dir(dir)
        .stdout(fs::File::create(&out)?)
        .status();
    let why = match done {
        Ok(status) if status.success() => return Ok(out),
        Ok(status) => format!("tar ended with {status}"),
        Err(e) => format!("tar didn't start: {e}"),
    };
    let _ = fs::remove_file(&out);
    Err(io::Error::other(why))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn masked(lines: &[&str], names: &[&str]) -> Vec<String> {
        let mut m = Mask::default();
        names.iter().for_each(|n| m.name(n));
        lines.iter().for_each(|l| m.learn(l));
        lines.iter().map(|l| m.line(l)).collect()
    }

    const T: &str = "2026-12-25T01:32:09.710291Z  INFO ";

    #[test]
    fn people_files_and_addresses_dont_get_out() {
        let lines = [
            r#"WirDrop::engine: ready as Jane's PC (Apple IDs: 2, media taken as is: HEVC true, HEIF true)"#,
            r#"WirDrop::engine: sending 1 file(s) to 홍길동의 iPhone ([fe80::a01b:3cff:fe4d:5e6f%57]:8770) as account 1"#,
            r#"WirDrop::engine: send 1 to 홍길동의 iPhone: Failed { reason: "E:\\Users\\jane\\Tax 2025 (final).zip is too large for an archive" }"#,
            r#"WirDrop::tray::hub::send: job 3: a link to Carol iPad"#,
            r#"WirDrop::engine: sending a link to Dave Mac ([fe80::1:2]:8770) as account 0"#,
            r#"wirdrop::airdrop: /Discover [fe80::6855:44ff:fe33:2211%57]:8770: Bob phone knows us as its own device, sending as account 0"#,
            r#"owly_awdl::driver: add peer a2:1b:3c:4d:5e:6f (janes-macbook)"#,
            r#"owly_airdrop::driver::receiver: /Ask {"SenderComputerName": "Bob phone", "FileName": "secret plan.pdf", "FileSize": 12}"#,
            r#"owly_airdrop::proto::receiver: /Ask offers "secret plan.pdf" as "./secret plan.pdf" (Some(12) bytes, type "com.adobe.pdf", dir false)"#,
            r#"WirDrop::tray::hub: pressed: reveal:E:\Users\jane\secret plan.pdf"#,
            r#"WirDrop::tray::hub: pressed: url:https://bank.example/account?id=1"#,
            r#"WirDrop::tray::hub: change: DeviceName("Jane's old PC")"#,
            r#"WirDrop::engine: starting the link: EngineConfig { name: "Jane's PC", save_dir: "E:\\Users\\jane" }"#,
            r#"WirDrop::tray::hub: Apple ID sign-in failed: jane.doe+x@example.co.uk or +82 10-1234-5678 is wrong"#,
            r#"owly_airdrop::driver::mdns: mDNS: heard fe80::a01b:3cff:fe4d:5e6f answer: CLink-a1b2c3d4e5f6._companion-link._tcp.local., janes-macbook.local."#,
            r#"wirdrop::airdrop: receiving as Jane's PC on [fe80::1:2]:8770 (service 4d5e6f708192)"#,
            r#"WirDrop::driver: driver: USB\VID_0BDA&PID_8912\B0C1D2E3F405 is on WinUSB already"#,
            r#"WirDrop::tray::hub: something about D:\jane\일기.txt and Bob phone"#,
            r#"WirDrop::engine: send 2 to iPhone: Failed { reason: "secret plan.pdf has a name the receiver can't take" }"#,
            r#"WirDrop::engine: send 2 to iPhone: Failed { reason: "secret plan.pdf is too large for a CPIO archive" }"#,
            r#"owly_airdrop::driver::mdns: mDNS: heard fe80::a01b:3cff:fe4d:5e6f answer: F.6.E.5.D.4.E.F.F.F.C.3.B.1.0.A.0.0.0.0.0.0.0.0.0.0.0.0.0.8.E.F.ip6.arpa."#,
            r#"wirdrop::airdrop: AWDL peer a2:1b:3c:4d:5e:6f is Bob phone, found by knocking (attempt 2)"#,
            r#"WirDrop::ipc: ignoring a message I can't read (x): {"url":"https://bank.example"}"#,
        ];
        let lines: Vec<String> = lines.iter().map(|l| format!("{T}{l}")).collect();
        let out = masked(&lines.iter().map(String::as_str).collect::<Vec<_>>(), &[]).join("\n");
        for secret in [
            "Jane",
            "jane",
            "홍길동",
            "Bob",
            "Carol",
            "Dave",
            "secret",
            "Tax",
            "bank",
            "example",
            "1234",
            "일기",
            "a01b",
            "3c:4d",
            "4d5e6f",
            "B0C1D2",
            "a1b2c3",
            "old PC",
            "D.4.E",
            "6.E.5",
        ] {
            assert!(!out.contains(secret), "{secret} is still there:\n{out}");
        }
    }

    /// 가려도 무슨 일이 있었는지는 읽힙니다.
    #[test]
    fn what_happened_stays() {
        let raw = [
            "2026-12-25T01:33:26.629358Z  INFO WirDrop::engine: send 1 to iPhone: accepted after 0.29 s, then 8600.0 MB delivered in 125.12 s (68.7 MB/s)",
            "2026-12-25T01:33:26.629358Z  INFO wirdrop::usbfwd: usbfwd: primary channel moves 12 (avg 170 us, max 402 us, failed 0)",
            "2026-12-25T01:33:26.629358Z  INFO WirDrop::tray::hub: adapter: Some(\"Realtek RTL8912AU (ipTIME BE6500UA)\"), Explorer menu: true",
            "2026-12-25T01:33:26.629358Z DEBUG owly_airdrop::driver::receiver: -> \"HTTP/1.1 200 OK\"",
            "2026-12-25T01:33:26.629358Z  INFO wirdrop::usbfwd: usbfwd: adapter RTL8912AU (0bda:8912), UDP 127.0.0.1:47000 <-> 127.0.0.1:47001",
        ];
        assert_eq!(masked(&raw, &[]), raw);
        // 같은 기기의 MAC과 링크 주소가 같은 번호를 받습니다.
        let out = masked(
            &[
                "remove peer a2:1b:3c:4d:5e:6f",
                "peer=[fe80::a01b:3cff:fe4d:5e6f%57]:49899",
                "remove peer a2:1b:3c:4d:5e:70",
                "can't open C:\\x\\y.txt: denied (os error 5)",
                "Failed { reason: \"connection closed before a response\" }",
                r"service installed in C:\Program Files\WirDrop",
                r"no room in C:\Program Files\WirDrop-other\a.txt",
                r"no room in C:\Program Files\WirDrop\a.txt",
            ],
            &[],
        );
        assert_eq!(
            out,
            [
                "remove peer <mac-1>",
                "peer=[<ip-of-mac-1>%57]:49899",
                "remove peer <mac-2>",
                "can't open <path> (os error 5)",
                "Failed { reason: connection closed before a response }",
                "service installed in %APP%",
                "no room in <path>",
                "no room in <path>",
            ]
        );
    }

    /// 두 번째는 첫 번째를 덮지 않고, 안에는 준 파일이 있습니다. 폴더 이름에 Windows의 시스템 언어에
    /// 없는 글자가 있어도 됩니다: 이 이름을 다 담는 코드 페이지는 없습니다.
    #[test]
    fn packs_a_new_zip_each_time() {
        let base = tempfile::tempdir().unwrap();
        let (work, to) = (base.path().join("홍길동 é"), base.path().join("바탕 화면 ไทย é"));
        fs::create_dir(&work).unwrap();
        fs::create_dir(&to).unwrap();
        fs::write(work.join("about.txt"), "hello").unwrap();
        let (a, b) = (pack(&work, &to).unwrap(), pack(&work, &to).unwrap());
        assert_eq!((a, b.clone()), (to.join("WirDrop-logs.zip"), to.join("WirDrop-logs-2.zip")));
        let zip = fs::read(b).unwrap();
        assert!(zip.starts_with(b"PK\x03\x04"), "not a ZIP");
        assert!(zip.windows(9).any(|w| w == b"about.txt"));
    }

    /// 이 PC의 진짜 로그로 (있을 때만): 설정에 있는 이름과 주소 꼴이 하나도 남지 않습니다.
    /// cargo test -p wirdrop-app real_logs -- --ignored --nocapture
    #[test]
    #[ignore = "reads this PC's own logs"]
    fn real_logs_come_out_clean() {
        let settings = Settings::load();
        let dir = std::env::temp_dir().join("wirdrop-masked-logs");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let n = write_masked(&crate::paths::data_dir().join("logs"), &dir, &settings).unwrap();
        eprintln!("{n} logs in {}", dir.display());
        for e in fs::read_dir(&dir).unwrap().flatten() {
            let text = fs::read_to_string(e.path()).unwrap();
            for r in [&*MAC, &*UUID, &*EMAIL, &*URL, &*PHONE, &*HEX, &*PATH] {
                if let Some(m) = r.find_iter(&text).find(|m| m.as_str() != "ff:ff:ff:ff:ff:ff") {
                    panic!("{:?} in {:?}", m.as_str(), e.file_name());
                }
            }
            for name in settings.people.iter().map(|p| &p.name).chain([&settings.device_name]) {
                assert!(
                    name == "iPhone" || name == "iPad" || !text.contains(name.as_str()),
                    "a name in {:?}",
                    e.file_name()
                );
            }
        }
    }
}
