//! settings.json: 사용자가 고른 것과 우리에게 파일을 보낸 사람들. 파일은 트레이 앱이 맡고, 메뉴가
//! 바꿉니다.
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// iPhone에 이 PC를 보일 수 있는 Mac들 (iPhone은 모델 이름으로 기기 그림을 그립니다): 모델 이름과
/// 부를 이름. 종류마다 나온 지 1년 지난 가장 새 모델입니다 (Apple의 "Mac 모델 식별하기" 페이지,
/// 2026년 9월): iPhone은 자기 iOS가 아는 Mac의 그림만 있고, 이것들은 이미 최신 모습입니다.
pub const MODELS: &[(&str, &str)] = &[
    // iMac (24형, 2024, 포트 4개): M4.
    ("Mac16,3", "iMac"),
    // MacBook Pro (14형, M5, 2025).
    ("Mac17,2", "MacBook Pro"),
    // MacBook Air (13형, M4, 2025).
    ("Mac16,12", "MacBook Air"),
    // Mac mini (2024): M4.
    ("Mac16,10", "Mac mini"),
    // Mac Studio (2025): M4 Max.
    ("Mac16,9", "Mac Studio"),
    // Mac Pro (2023): M2 Ultra.
    ("Mac14,8", "Mac Pro"),
];

/// 보내는 사람 한 명에 대한 규칙.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// 매번 묻기.
    #[default]
    Default,
    Accept,
    Block,
}

/// 우리에게 파일을 보낸 사람: 기기가 Apple ID 기록을 보냈으면 사람, 아니면 기기.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Person {
    pub key: String,
    /// 보낸 기기가 마지막으로 알려 준 이름.
    pub name: String,
    pub model: String,
    #[serde(default)]
    pub rule: Rule,
    #[serde(default)]
    pub apple_id: bool,
    #[serde(default)]
    pub last_seen: u64,
    /// 우리에게 무언가 보낸 그 사람의 모든 기기 이름, 먼저 보낸 것이 먼저: 한 사람의 iPhone과
    /// iPad는 키(Apple ID)를 함께 쓰고, name은 마지막 것뿐입니다.
    #[serde(default)]
    pub devices: Vec<String>,
}

impl Person {
    /// Apple ID를 증명한 사람입니다 ([crate::record::person_key] 참고). 아니면 기기 이름과 모델로만 알고,
    /// 그것은 누구나 똑같이 댈 수 있으므로 "항상 수락"을 두지 않습니다.
    pub fn proven(&self) -> bool {
        self.key.starts_with("apple:")
    }

    /// 메뉴에 쓸 기기 이름들: 다른 기기가 보내기 전까지는 마지막으로 보낸 기기 하나.
    pub fn device_names(&self) -> String {
        if self.devices.len() > 1 {
            self.devices.join(", ")
        } else {
            self.name.clone()
        }
    }
}

/// 우리가 보낸 적 있는 기기. 탐색기 메뉴에 다시 내보입니다.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Recent {
    pub name: String,
    pub model: Option<String>,
    pub last_used: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// iPhone에 보이는 이 PC의 이름.
    pub device_name: String,
    pub receive: bool,
    /// 연락처와 이 PC Apple ID의 기기에만 보이고 모든 사람에게는 보이지 않습니다. 누구인지 알려면
    /// Apple ID가 있어야 하므로, 없으면 모든 사람에게 보입니다.
    pub contacts_only: bool,
    /// 받은 것을 클립보드에도 올립니다 (clipboard.rs): 바로 붙여 넣을 수 있게.
    pub clipboard: bool,
    pub save_dir: PathBuf,
    pub people: Vec<Person>,
    pub recent: Vec<Recent>,
    /// iPhone에 알릴 모델, [MODELS] 중 하나. None이면 알아서 고릅니다 (win::auto_model 참고).
    pub model: Option<String>,
    /// 아일랜드가 나오는 자리: wirdrop_island::Position 키 ("top", "bottom-right", ...).
    pub island_at: String,
    /// 큰 파일을 받을 때 6 GHz로 옮겨도 됩니다. 메뉴에는 없습니다: 6 GHz에서 말썽이면 이 파일에서 끕니다.
    pub six_ghz: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            device_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into()),
            receive: true,
            contacts_only: false,
            clipboard: true,
            save_dir: crate::paths::downloads(),
            people: Vec::new(),
            recent: Vec::new(),
            model: None,
            island_at: "top".into(),
            six_ghz: true,
        }
    }
}

const MAX_RECENT: usize = 6;

impl Settings {
    pub fn load() -> Settings {
        let text = std::fs::read_to_string(crate::paths::settings_file()).unwrap_or_default();
        Settings::parse(&text)
    }

    fn parse(text: &str) -> Settings {
        let mut settings: Settings = serde_json::from_str(text).unwrap_or_default();
        // 예전 목록의 모델: 다시 고릅니다.
        settings.model = settings.model.filter(|m| MODELS.iter().any(|(id, _)| id == m));
        // 0.2.14까지는 이름으로만 아는 기기도 "항상 수락"으로 둘 수 있었습니다: 다시 묻습니다.
        for p in settings.people.iter_mut().filter(|p| !p.proven() && p.rule == Rule::Accept) {
            p.rule = Rule::Default;
        }
        settings
    }

    pub fn save(&self) -> io::Result<()> {
        let path = crate::paths::settings_file();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(io::Error::other)?)?;
        std::fs::rename(tmp, path)
    }

    pub fn person(&self, key: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.key == key)
    }

    /// 보낸 사람을 기록합니다. 처음 보는 사람이면 true.
    pub fn note_person(&mut self, key: &str, name: &str, model: &str, apple_id: bool) -> bool {
        let now = now();
        if let Some(p) = self.people.iter_mut().find(|p| p.key == key) {
            // 목록이 생기기 전부터 있던 것: 알려져 있던 기기.
            if p.devices.is_empty() && !p.name.is_empty() {
                p.devices.push(p.name.clone());
            }
            if !p.devices.iter().any(|d| d == name) {
                p.devices.push(name.to_string());
            }
            p.name = name.to_string();
            p.model = model.to_string();
            p.apple_id = apple_id;
            p.last_seen = now;
            return false;
        }
        self.people.push(Person {
            key: key.to_string(),
            name: name.to_string(),
            model: model.to_string(),
            rule: Rule::Default,
            apple_id,
            last_seen: now,
            devices: vec![name.to_string()],
        });
        true
    }

    pub fn set_rule(&mut self, key: &str, rule: Rule) {
        if let Some(p) = self.people.iter_mut().find(|p| p.key == key)
            && (p.proven() || rule != Rule::Accept)
        {
            p.rule = rule;
        }
    }

    pub fn forget(&mut self, key: &str) {
        self.people.retain(|p| p.key != key);
    }

    pub fn note_recent(&mut self, name: &str, model: Option<String>) {
        self.recent.retain(|r| !r.name.eq_ignore_ascii_case(name));
        self.recent.insert(
            0,
            Recent {
                name: name.to_string(),
                model,
                last_used: now(),
            },
        );
        self.recent.truncate(MAX_RECENT);
    }
}

/// 1970년부터의 초.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_proven_apple_id_is_always_accepted() {
        let person = |key: &str, rule: &str| format!(r#"{{"key":"{key}","name":"iPhone","model":"iPhone","rule":"{rule}"}}"#);
        let people = [
            person("device:iPhone|iPhone", "accept"),
            person("device:Bad|iPhone", "block"),
            person("apple:1", "accept"),
        ];
        let mut s = Settings::parse(&format!(r#"{{"people":[{}]}}"#, people.join(",")));
        let rules = |s: &Settings| s.people.iter().map(|p| p.rule).collect::<Vec<_>>();
        assert_eq!(rules(&s), [Rule::Default, Rule::Block, Rule::Accept]);
        s.set_rule("device:iPhone|iPhone", Rule::Accept);
        s.set_rule("apple:1", Rule::Default);
        assert_eq!(rules(&s), [Rule::Default, Rule::Block, Rule::Default]);
        s.set_rule("apple:1", Rule::Accept);
        assert_eq!(s.people[2].rule, Rule::Accept);
    }

    #[test]
    fn six_ghz_is_on_unless_the_file_says_no() {
        assert!(Settings::parse(r#"{"island_at":"top"}"#).six_ghz);
        assert!(!Settings::parse(r#"{"six_ghz":false}"#).six_ghz);
    }
}
