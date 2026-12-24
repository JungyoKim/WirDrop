//! 누구의 것인지 알 만큼만 읽는 Apple ID 확인 기록 (CMS 서명된 XML plist).

pub use wirdrop::owly_airdrop::proto::apple_id::alt_dsid;

/// /Ask를 보낸 사람의 고정된 키: 증명한 Apple ID(owly의 Request::account), 없으면 기기 이름과 모델.
/// 기록에서 직접 읽지 않습니다: 기록에는 보낸 사람이 끼워 넣은, 서명되지 않은 값도 있을 수 있습니다.
/// settings.json에 남지 않도록 Apple ID 부분은 해시합니다.
pub fn person_key(account: Option<&str>, name: &str, model: &str) -> String {
    match account {
        Some(id) => format!("apple:{:016x}", fnv1a(id.as_bytes())),
        None => format!("device:{name}|{model}"),
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_alt_dsid() {
        let rec = b"\x30\x82junk<?xml version=\"1.0\"?><plist><dict><key>Version</key><integer>2</integer><key>altDsID</key>\n\t<string> 001234-05-abcd </string></dict></plist>\x00";
        assert_eq!(alt_dsid(rec).as_deref(), Some("001234-05-abcd"));
        assert_eq!(alt_dsid(b"<key>altDsID</key><integer>1</integer><string>x</string>"), None);
        assert!(person_key(Some("001234-05-abcd"), "a", "b").starts_with("apple:"));
        assert_eq!(person_key(None, "Min's iPhone", "iPhone"), "device:Min's iPhone|iPhone");
    }
}
