//! 알림 영역 아이콘을 위한 Fluent 메뉴: Windows 11 앱들이 띄우는 WinUI 3의 MenuFlyout와 같은
//! 모양과 움직임을 아이콘, 켜고 끄기, 라디오 묶음, 하위 메뉴와 함께 화면의 한 점에 엽니다. 메뉴로
//! 물을 수 없는 것은 한 줄 입력([Menu::ask_text])을 한 점을 가운데로 엽니다. 태그로 연
//! 메뉴([Menu::show_tagged])는 열린 채로 바꿀 수 있어([Menu::update]) 보는 동안 바뀌는 목록에
//! 씁니다. 첫 줄이 손잡이([Entry::handle])인 메뉴와 한 줄 입력은 제목을 잡고 창처럼 옮길 수
//! 있습니다.
//!
//! WinUI를 쓰지 않습니다. WinUI 3는 125 MB짜리 Windows App Runtime을 따로 깔아야 하고 메뉴 하나에
//! 메모리 65 MB를 늘 쥡니다. 여기서는 섬처럼 Windows에 이미 있는 합성기와 Direct2D로 같은 그림을
//! 직접 그립니다. 치수, 색, 배치와 동작의 규칙은 WinUI의 소스(microsoft-ui-xaml 2.7.2, MIT)에서
//! 옮겼고, 실제 WinUI 메뉴를 찍은 것과 픽셀로 견주었습니다. 메뉴는 자기 스레드에서 돌고, [Menu]는
//! 어느 스레드에서든 메뉴를 여는 손잡이입니다.

mod access;
mod acrylic;
mod clipboard;
mod edit;
mod field;
mod gfx;
mod ime;
mod layout;
mod placement;
mod popup;
mod style;
mod window;

use std::sync::mpsc;

use windows::core::Result;

#[doc(hidden)]
pub use style::force_theme;

/// 메뉴 한 줄.
#[derive(Clone, Debug)]
pub struct Entry {
    kind: Kind,
    text: String,
    glyph: Option<char>,
    enabled: bool,
    handle: bool,
}

#[derive(Clone, Debug)]
enum Kind {
    Item(String),
    Toggle(String, bool),
    Radio { key: String, checked: bool },
    Sub(Vec<Entry>),
    Separator,
}

impl Entry {
    /// 할 일. 고르면 key를 클릭 처리기에 넘깁니다.
    pub fn item(key: impl Into<String>, text: impl Into<String>) -> Self {
        Self::new(Kind::Item(key.into()), text)
    }

    /// 고르기보다 읽는 줄: 상태, 값.
    pub fn label(text: impl Into<String>) -> Self {
        Self::new(Kind::Item(String::new()), text).enabled(false)
    }

    /// 켜고 끄는 설정: 켜져 있으면 아이콘 열에 체크가 있어 글이 아이콘 줄의 글과 맞습니다
    /// (TranslucentTB의 메뉴도 그렇습니다).
    pub fn toggle(key: impl Into<String>, text: impl Into<String>, checked: bool) -> Self {
        Self::new(Kind::Toggle(key.into(), checked), text)
    }

    /// 여럿 중 하나: 고른 것은 아이콘 열에 점이 있습니다.
    pub fn radio(key: impl Into<String>, text: impl Into<String>, checked: bool) -> Self {
        Self::new(Kind::Radio { key: key.into(), checked }, text)
    }

    pub fn sub(text: impl Into<String>, items: Vec<Entry>) -> Self {
        Self::new(Kind::Sub(items), text)
    }

    pub fn separator() -> Self {
        Self::new(Kind::Separator, "")
    }

    /// 글 옆의 Segoe Fluent Icons 아이콘.
    pub fn glyph(mut self, glyph: char) -> Self {
        self.glyph = Some(glyph);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// 이 줄을 잡으면 제목 표시줄이 창을 옮기듯 메뉴가 움직입니다: 메뉴의 첫 줄, 읽기만 하는 줄에
    /// 씁니다 (눌러도 아무 일 없음).
    pub fn handle(mut self) -> Self {
        self.handle = true;
        self
    }

    fn new(kind: Kind, text: impl Into<String>) -> Self {
        Entry {
            kind,
            text: text.into(),
            glyph: None,
            enabled: true,
            handle: false,
        }
    }

    /// 아이콘 열에 보이는 글자: 자기 아이콘이거나 체크, 점.
    fn mark(&self) -> Option<char> {
        match self.kind {
            Kind::Toggle(_, checked) => checked.then_some(style::CHECK),
            Kind::Radio { checked, .. } => checked.then_some(style::DOT),
            _ => self.glyph,
        }
    }

    /// 자기 아이콘이 없는 읽기 줄은 제목입니다: 아이콘이 다른 줄을 밀어내는 글 열이 아니라 아이콘이
    /// 시작하는 곳에서 시작합니다.
    fn heading(&self) -> bool {
        matches!(&self.kind, Kind::Item(key) if key.is_empty()) && !self.enabled && self.glyph.is_none()
    }

    /// 가리키고 고를 수 있는 줄.
    fn live(&self) -> bool {
        self.enabled && !matches!(self.kind, Kind::Separator)
    }

    fn sub_items(&self) -> Option<&[Entry]> {
        match &self.kind {
            Kind::Sub(items) => Some(items),
            _ => None,
        }
    }

    fn key(&self) -> &str {
        match &self.kind {
            Kind::Item(key) | Kind::Toggle(key, _) | Kind::Radio { key, .. } => key,
            _ => "",
        }
    }
}

type OnClick = Box<dyn Fn(String) + Send>;
type OnText = Box<dyn FnOnce(String) + Send>;

/// 메뉴가 열리는 곳 (물리 화면 픽셀).
#[derive(Clone, Copy, Debug)]
enum At {
    /// 한 점에 붙여서.
    Point(i32, i32),
    /// 한 점을 가운데로.
    Centre(i32, i32),
}

/// 메뉴 스레드가 할 일.
enum Job {
    Open { at: At, entries: Vec<Entry>, tag: u64 },
    Update { tag: u64, entries: Vec<Entry> },
    Close { tag: u64 },
    Ask { x: i32, y: i32, ask: field::Question },
}

/// 메뉴 스레드로 가는 길.
#[derive(Clone)]
pub struct Menu {
    jobs: mpsc::Sender<Job>,
    waker: window::Waker,
}

impl Menu {
    /// 메뉴 스레드를 시작합니다. on_click은 그 스레드에서 고른 항목의 key를 받습니다: 거기서 막지
    /// 말고 넘기세요.
    pub fn start(on_click: impl Fn(String) + Send + 'static) -> Result<Menu> {
        let (jobs, rx) = mpsc::channel();
        let waker = window::spawn(rx, Box::new(on_click))?;
        Ok(Menu { jobs, waker })
    }

    fn send(&self, job: Job) -> bool {
        self.jobs.send(job).is_ok() && self.waker.wake()
    }

    /// entries를 물리 화면 픽셀 x, y에 메뉴로 엽니다. 열린 메뉴가 있으면 그것을 대신합니다. 자리가
    /// 있는 쪽으로 점의 위나 아래, 왼쪽이나 오른쪽에 열리고, 작업 표시줄 위의 점은 Windows 자체
    /// 플라이아웃처럼 조금 떼어 둡니다. 메뉴 스레드가 사라졌으면 false.
    pub fn show(&self, x: i32, y: i32, entries: Vec<Entry>) -> bool {
        self.show_tagged(x, y, entries, 0)
    }

    /// [Menu::show]와 같되 열린 채로 [Menu::update]가 바꿀 수 있는 메뉴: tag가 그 이름입니다 (0이
    /// 아님).
    pub fn show_tagged(&self, x: i32, y: i32, entries: Vec<Entry>, tag: u64) -> bool {
        self.send(Job::Open {
            at: At::Point(x, y),
            entries,
            tag,
        })
    }

    /// [Menu::show_tagged]와 같되 x, y를 가운데로 엽니다 (안 맞으면 화면 가장자리 안으로 들임):
    /// 닫힌 다른 앱의 메뉴를 이어받는 메뉴라 모든 항목이 마우스에서 가깝게.
    pub fn show_centred(&self, x: i32, y: i32, entries: Vec<Entry>, tag: u64) -> bool {
        self.send(Job::Open {
            at: At::Centre(x, y),
            entries,
            tag,
        })
    }

    /// 태그가 tag인 메뉴가 아직 열려 있으면 항목을 바꾸고, 아니면 아무것도 하지 않습니다. 메뉴
    /// 스레드가 사라졌으면 false.
    pub fn update(&self, tag: u64, entries: Vec<Entry>) -> bool {
        self.send(Job::Update { tag, entries })
    }

    /// 태그가 tag인 메뉴가 아직 열린 그 메뉴면 닫고, 아니면 아무것도 하지 않습니다. 메뉴 스레드가
    /// 사라졌으면 false.
    pub fn close(&self, tag: u64) -> bool {
        self.send(Job::Close { tag })
    }

    /// x, y를 가운데로 (안 맞으면 화면 가장자리 안으로) 한 줄 입력을 엽니다. 열린 메뉴가 있으면
    /// 대신합니다: 위에 title, initial을 모두 선택해 담은 입력 상자, 아래에 hint. Enter는 입력한
    /// 것을 메뉴 스레드에서 on_done에 넘기고, Esc나 다른 곳을 누르면 넘기지 않고 닫으며 on_done은
    /// 불리지 않고 버려집니다. 메뉴 스레드가 사라졌으면 false.
    pub fn ask_text(&self, x: i32, y: i32, title: &str, initial: &str, hint: &str, on_done: impl FnOnce(String) + Send + 'static) -> bool {
        self.send(Job::Ask {
            x,
            y,
            ask: field::Question {
                title: title.into(),
                initial: initial.into(),
                hint: hint.into(),
                on_done: Box::new(on_done),
            },
        })
    }
}
