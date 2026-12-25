//! 연락처의 전화번호를 Apple이 해시할 법한 표기로. Apple은 국가 번호를 붙이고 +를 뺀 숫자를
//! 해시합니다 (자기 연락처 카드가 이 PC의 신원 기록과 "phone e164-no-plus"로 맞았습니다). 사람들은
//! 보통 자기 나라에서 거는 대로 적어 두므로, 이 PC의 나라를 보고 국가 번호를 붙입니다.
use std::collections::BTreeSet;

/// 나라의 전화 걸기 규칙.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dialing {
    /// 국가 번호.
    code: &'static str,
    /// 국제 전화 앞자리. "00"은 어디서나 함께 봅니다.
    abroad: &'static [&'static str],
    /// 나라 안에서 걸 때만 붙이는 앞자리 (국가 번호 뒤에서는 뺍니다).
    trunk: &'static str,
}

/// 국가 번호와 그것을 쓰는 나라들 (ITU-T E.164, ISO 3166-1).
const CODES: &[(&str, &str)] = &[
    ("1", "US CA PR DO JM TT BS BB AG AI BM VG VI KY GD MS TC LC VC DM KN SX GU MP AS"),
    ("7", "RU KZ"),
    ("20", "EG"),
    ("27", "ZA"),
    ("30", "GR"),
    ("31", "NL"),
    ("32", "BE"),
    ("33", "FR"),
    ("34", "ES"),
    ("36", "HU"),
    ("39", "IT VA"),
    ("40", "RO"),
    ("41", "CH"),
    ("43", "AT"),
    ("44", "GB GG IM JE"),
    ("45", "DK"),
    ("46", "SE"),
    ("47", "NO SJ"),
    ("48", "PL"),
    ("49", "DE"),
    ("51", "PE"),
    ("52", "MX"),
    ("53", "CU"),
    ("54", "AR"),
    ("55", "BR"),
    ("56", "CL"),
    ("57", "CO"),
    ("58", "VE"),
    ("60", "MY"),
    ("61", "AU CX CC"),
    ("62", "ID"),
    ("63", "PH"),
    ("64", "NZ PN"),
    ("65", "SG"),
    ("66", "TH"),
    ("81", "JP"),
    ("82", "KR"),
    ("84", "VN"),
    ("86", "CN"),
    ("90", "TR"),
    ("91", "IN"),
    ("92", "PK"),
    ("93", "AF"),
    ("94", "LK"),
    ("95", "MM"),
    ("98", "IR"),
    ("211", "SS"),
    ("212", "MA EH"),
    ("213", "DZ"),
    ("216", "TN"),
    ("218", "LY"),
    ("220", "GM"),
    ("221", "SN"),
    ("222", "MR"),
    ("223", "ML"),
    ("224", "GN"),
    ("225", "CI"),
    ("226", "BF"),
    ("227", "NE"),
    ("228", "TG"),
    ("229", "BJ"),
    ("230", "MU"),
    ("231", "LR"),
    ("232", "SL"),
    ("233", "GH"),
    ("234", "NG"),
    ("235", "TD"),
    ("236", "CF"),
    ("237", "CM"),
    ("238", "CV"),
    ("239", "ST"),
    ("240", "GQ"),
    ("241", "GA"),
    ("242", "CG"),
    ("243", "CD"),
    ("244", "AO"),
    ("245", "GW"),
    ("246", "IO"),
    ("248", "SC"),
    ("249", "SD"),
    ("250", "RW"),
    ("251", "ET"),
    ("252", "SO"),
    ("253", "DJ"),
    ("254", "KE"),
    ("255", "TZ"),
    ("256", "UG"),
    ("257", "BI"),
    ("258", "MZ"),
    ("260", "ZM"),
    ("261", "MG"),
    ("262", "RE YT"),
    ("263", "ZW"),
    ("264", "NA"),
    ("265", "MW"),
    ("266", "LS"),
    ("267", "BW"),
    ("268", "SZ"),
    ("269", "KM"),
    ("290", "SH"),
    ("291", "ER"),
    ("297", "AW"),
    ("298", "FO"),
    ("299", "GL"),
    ("350", "GI"),
    ("351", "PT"),
    ("352", "LU"),
    ("353", "IE"),
    ("354", "IS"),
    ("355", "AL"),
    ("356", "MT"),
    ("357", "CY"),
    ("358", "FI AX"),
    ("359", "BG"),
    ("370", "LT"),
    ("371", "LV"),
    ("372", "EE"),
    ("373", "MD"),
    ("374", "AM"),
    ("375", "BY"),
    ("376", "AD"),
    ("377", "MC"),
    ("378", "SM"),
    ("380", "UA"),
    ("381", "RS"),
    ("382", "ME"),
    ("383", "XK"),
    ("385", "HR"),
    ("386", "SI"),
    ("387", "BA"),
    ("389", "MK"),
    ("420", "CZ"),
    ("421", "SK"),
    ("423", "LI"),
    ("500", "FK GS"),
    ("501", "BZ"),
    ("502", "GT"),
    ("503", "SV"),
    ("504", "HN"),
    ("505", "NI"),
    ("506", "CR"),
    ("507", "PA"),
    ("508", "PM"),
    ("509", "HT"),
    ("590", "GP BL MF"),
    ("591", "BO"),
    ("592", "GY"),
    ("593", "EC"),
    ("594", "GF"),
    ("595", "PY"),
    ("596", "MQ"),
    ("597", "SR"),
    ("598", "UY"),
    ("599", "CW BQ"),
    ("670", "TL"),
    ("672", "NF AQ"),
    ("673", "BN"),
    ("674", "NR"),
    ("675", "PG"),
    ("676", "TO"),
    ("677", "SB"),
    ("678", "VU"),
    ("679", "FJ"),
    ("680", "PW"),
    ("681", "WF"),
    ("682", "CK"),
    ("683", "NU"),
    ("685", "WS"),
    ("686", "KI"),
    ("687", "NC"),
    ("688", "TV"),
    ("689", "PF"),
    ("690", "TK"),
    ("691", "FM"),
    ("692", "MH"),
    ("850", "KP"),
    ("852", "HK"),
    ("853", "MO"),
    ("855", "KH"),
    ("856", "LA"),
    ("880", "BD"),
    ("886", "TW"),
    ("960", "MV"),
    ("961", "LB"),
    ("962", "JO"),
    ("963", "SY"),
    ("964", "IQ"),
    ("965", "KW"),
    ("966", "SA"),
    ("967", "YE"),
    ("968", "OM"),
    ("970", "PS"),
    ("971", "AE"),
    ("972", "IL"),
    ("973", "BH"),
    ("974", "QA"),
    ("975", "BT"),
    ("976", "MN"),
    ("977", "NP"),
    ("992", "TJ"),
    ("993", "TM"),
    ("994", "AZ"),
    ("995", "GE"),
    ("996", "KG"),
    ("998", "UZ"),
];

/// 이 나라(ISO 3166 두 글자)의 규칙. 모르는 나라면 None.
fn dialing(region: &str) -> Option<Dialing> {
    let code = CODES.iter().find(|(_, regions)| regions.split(' ').any(|r| r == region))?.0;
    let abroad: &[&str] = match region {
        _ if code == "1" => &["011"],
        "JP" => &["010"],
        "AU" | "CX" | "CC" => &["0011"],
        "RU" | "KZ" | "BY" | "TM" => &["810"],
        "HK" | "SG" | "TH" | "KH" | "ID" => &["001"],
        "TW" => &["002"],
        _ => &[],
    };
    // 이탈리아처럼 0까지 번호인 나라도 있지만, 0을 둔 표기도 함께 만들므로 여기서 가르지 않습니다.
    let trunk = match region {
        _ if code == "1" => "1",
        "RU" | "KZ" | "BY" | "TM" => "8",
        "HU" => "06",
        _ => "0",
    };
    Some(Dialing { code, abroad, trunk })
}

/// 번호 raw를 Apple이 해시할 법한 표기들: 국가 번호를 붙인 것(+가 있는 것과 없는 것), 나라 안에서
/// 거는 것, 적힌 숫자 그대로. regions는 이 PC의 나라들이고, 국가 번호 없는 번호는 그 나라 것으로
/// 봅니다. 앞의 것이 더 그럴듯합니다. 이름은 로그용입니다.
pub fn spellings(raw: &str, regions: &[String]) -> Vec<(&'static str, String)> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < 5 {
        return Vec::new();
    }
    let rules: Vec<Dialing> = regions.iter().filter_map(|r| dialing(r)).collect();
    // 국가 번호부터 적은 숫자들.
    let mut full: Vec<String> = Vec::new();
    if raw.trim_start().starts_with('+') {
        // "+44 (0)7700 ..."의 (0)은 나라 안에서만 거는 0입니다.
        if raw.contains("(0)") {
            full.push(raw.replacen("(0)", "", 1).chars().filter(char::is_ascii_digit).collect());
        }
        full.push(digits.clone());
    } else if let Some(rest) = rules
        .iter()
        .flat_map(|d| d.abroad)
        .chain(&["00"])
        .find_map(|p| digits.strip_prefix(p))
    {
        full.push(rest.to_string());
    } else {
        for d in &rules {
            if let Some(rest) = digits.strip_prefix(d.trunk) {
                full.push(format!("{}{rest}", d.code));
            }
            full.push(format!("{}{digits}", d.code));
        }
    }
    let mut out = Vec::new();
    for f in &full {
        out.push(("e164", format!("+{f}")));
        out.push(("e164-no-plus", f.clone()));
    }
    out.push(("as-written", digits.clone()));
    if !raw.trim_start().starts_with('+') {
        // 국가 번호를 +없이 적었을 수도 있습니다.
        out.push(("as-written-plus", format!("+{digits}")));
    }
    for d in &rules {
        for f in &full {
            if let Some(rest) = f.strip_prefix(d.code).filter(|r| !r.starts_with(d.trunk)) {
                out.push(("national", format!("{}{rest}", d.trunk)));
            }
        }
    }
    let mut seen = BTreeSet::new();
    out.retain(|(_, s)| seen.insert(s.clone()));
    out
}

/// 이 PC의 나라들: Windows 설정의 국가 또는 지역, 그리고 날짜와 숫자를 적는 방식의 나라. 외국에 사는
/// 사람은 둘이 다르기도 합니다.
#[cfg(windows)]
pub fn regions() -> Vec<String> {
    use windows_sys::Win32::Globalization::{GetUserDefaultGeoName, GetUserDefaultLocaleName};
    let text = |buf: &[u16], n: i32| String::from_utf16_lossy(&buf[..(n.max(1) as usize - 1).min(buf.len())]);
    let mut buf = [0u16; 85];
    // SAFETY: 크기를 준 지역 버퍼.
    let n = unsafe { GetUserDefaultGeoName(buf.as_mut_ptr(), buf.len() as i32) };
    let geo = text(&buf, n);
    // SAFETY: 위와 같습니다.
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    let locale = text(&buf, n);
    let mut out: Vec<String> = Vec::new();
    for r in [geo.as_str(), locale.rsplit('-').next().unwrap_or_default()] {
        let r = r.to_ascii_uppercase();
        if r.len() == 2 && dialing(&r).is_some() && !out.contains(&r) {
            out.push(r);
        }
    }
    out
}

#[cfg(not(windows))]
pub fn regions() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(raw: &str, region: &str) -> Vec<String> {
        spellings(raw, &[region.to_string()]).into_iter().map(|(_, s)| s).collect()
    }

    /// 적힌 번호가 그 나라에서 Apple이 해시하는 숫자로 읽힙니다.
    #[test]
    fn numbers_written_at_home_get_their_country_code() {
        for (region, raw, full) in [
            ("KR", "010-1234-5678", "821012345678"),
            ("KR", "02-123-4567", "8221234567"),
            ("US", "(415) 555-0100", "14155550100"),
            ("US", "1-415-555-0100", "14155550100"),
            ("CA", "604 555 0100", "16045550100"),
            ("JP", "090-1234-5678", "819012345678"),
            ("GB", "07700 900123", "447700900123"),
            ("DE", "0151 23456789", "4915123456789"),
            ("FR", "06 12 34 56 78", "33612345678"),
            ("ES", "612 345 678", "34612345678"),
            ("IT", "06 1234 5678", "390612345678"),
            ("IT", "347 123 4567", "393471234567"),
            ("RU", "8 (912) 345-67-89", "79123456789"),
            ("HU", "06 20 123 4567", "36201234567"),
            ("SA", "050 123 4567", "966501234567"),
            ("DK", "20 12 34 56", "4520123456"),
            ("HK", "9123 4567", "85291234567"),
        ] {
            assert!(all(raw, region).iter().any(|s| s == full), "{raw} in {region}: {:?}", all(raw, region));
        }
    }

    #[test]
    fn numbers_from_abroad_keep_their_own() {
        for region in ["KR", "US", "JP", "RU", "XX"] {
            assert_eq!(all("+82 10-1234-5678", region)[..2], ["+821012345678", "821012345678"]);
            assert_eq!(all("+1 (415) 555-0100", region)[..2], ["+14155550100", "14155550100"]);
        }
        assert_eq!(all("+44 (0)7700 900123", "US")[1], "447700900123");
        for (region, raw) in [
            ("KR", "0082 10 1234 5678"),
            ("US", "011 82 10 1234 5678"),
            ("JP", "010 82 10 1234 5678"),
            ("AU", "0011 82 10 1234 5678"),
        ] {
            assert_eq!(all(raw, region)[1], "821012345678", "{raw} in {region}");
        }
    }

    /// 한국에서는 전과 같은 표기가 모두 그대로 있습니다.
    #[test]
    fn korean_numbers_are_spelled_as_before() {
        let now = all("010-1234-5678", "KR");
        for s in ["+821012345678", "821012345678", "01012345678"] {
            assert!(now.iter().any(|n| n == s), "{s}: {now:?}");
        }
        assert!(all("+82 10-1234-5678", "KR").iter().any(|s| s == "01012345678"));
        assert!(all("821012345678", "KR").iter().any(|s| s == "+821012345678"));
    }

    #[test]
    fn an_unknown_region_guesses_nothing() {
        assert_eq!(all("090-1234-5678", "XX"), ["09012345678", "+09012345678"]);
        assert_eq!(all("112", "KR"), Vec::<String>::new());
    }

    /// 나라마다 국가 번호가 하나뿐이고, 국가 번호마다 한 줄뿐입니다.
    #[test]
    fn the_table_is_consistent() {
        let mut regions = BTreeSet::new();
        let mut codes = BTreeSet::new();
        for (code, list) in CODES {
            assert!(codes.insert(code), "{code} twice");
            for r in list.split(' ') {
                assert!(r.len() == 2 && r.bytes().all(|b| b.is_ascii_uppercase()), "{r:?}");
                assert!(regions.insert(r), "{r} twice");
            }
        }
        assert!(regions.len() > 230, "{}", regions.len());
    }
}
