//! 메뉴 스레드: 키보드를 받는 보이지 않는 창(주인 창)과 열린 메뉴들. 누르기, 가리키기, 글쇠, 하위
//! 메뉴가 열리고 닫히는 때는 WinUI의 MenuFlyoutPresenter와 CascadingMenuHelper를 따릅니다.
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Duration;

use windows::System::DispatcherQueueController;
use windows::UI::Composition::Compositor;
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::Win32::UI::Accessibility::UiaReturnRawElementProvider;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows::Win32::UI::Input::Ime::ISC_SHOWUICOMPOSITIONWINDOW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_F4, VK_LEFT, VK_RETURN, VK_RIGHT,
    VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCaretBlinkTime, GetCursorPos, GetForegroundWindow, GetMessagePos,
    GetMessageW, HC_ACTION, HHOOK, HWND_TOPMOST, IDC_ARROW, IDC_IBEAM, KillTimer, LWA_ALPHA, LoadCursorW, MA_NOACTIVATE, MSG, PostMessageW,
    RegisterClassExW, SPI_GETCARETTIMEOUT, SPI_GETCLIENTAREAANIMATION, SPI_GETMENUSHOWDELAY, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SendMessageW, SetCursor, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
    SetWindowsHookExW, ShowWindow, SystemParametersInfoW, TranslateMessage, UIS_INITIALIZE, UISF_HIDEFOCUS, UnhookWindowsHookEx, WH_MOUSE_LL,
    WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_CHANGEUISTATE, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_GETOBJECT, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION,
    WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_QUERYUISTATE, WM_RBUTTONDOWN, WM_SETCURSOR, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WindowFromPoint,
};
use windows::core::{BOOL, Error, PCWSTR, Result, w};

use crate::access::{self, Access, Act, Item, Panel, WM_ACT, What};
use crate::field::{Field, Question, Reply};
use crate::gfx::{Face, Gfx, Pen, device_lost};
use crate::layout::{self, Layout, Rect, Row};
use crate::placement::{Anchor, Screen, beside, centre, corner, screen_at};
use crate::popup::{Back, CLASS, Entrance, Popup, ROOT_SLIDE, SUB_SLIDE};
use crate::style::{CHEVRON_GLYPH, FOCUS, FOCUS_RADIUS, RADIUS, ROW_RADIUS, Theme};
use crate::{At, Entry, Job, Kind, OnClick, acrylic, ime};

const HOST: PCWSTR = w!("WirDrop.MenuHost");
/// 할 일이 왔습니다.
const WM_JOB: u32 = WM_APP + 1;
/// 주인 창이 앞에 서거나 물러났습니다: 메시지를 처리하는 중일 수 있어 나중에 봅니다.
const WM_FRONT: u32 = WM_APP + 2;
/// 메뉴 밖을 눌렀습니다 (주인 창이 앞에 서지 못했을 때만).
const WM_OUTSIDE: u32 = WM_APP + 3;
/// 화면 읽기 프로그램에 알릴 일이 쌓였습니다 (4는 [WM_ACT]).
const WM_TELL: u32 = WM_APP + 5;
/// 하위 메뉴를 열 때, 닫을 때, 그리고 쉬는 동안 그림 장치를 놓을 때.
const OPEN_TIMER: usize = 1;
const CLOSE_TIMER: usize = 2;
const REST_TIMER: usize = 3;
/// 입력 상자의 커서가 깜빡일 때.
const BLINK_TIMER: usize = 4;
/// 커서는 멈춘 뒤 이만큼 있다가 깜빡이기 시작합니다 (ms).
const BLINK_AFTER: u32 = 1000;
/// 마지막 메뉴가 닫히고 이만큼 지나면 합성기와 그림 장치를 놓습니다: 메뉴를 쓰지 않는 동안 메모리를
/// 쥐고 있지 않게.
const REST: u32 = 20_000;
/// 휠 한 칸에 움직이는 거리(유효 픽셀): 화면보다 긴 메뉴에서만 씁니다.
const WHEEL: f32 = 48.0;

/// 할 일이 왔다고 메뉴 스레드를 깨웁니다.
#[derive(Clone)]
pub struct Waker(isize);

impl Waker {
    /// 메뉴 스레드가 사라졌으면 false.
    pub fn wake(&self) -> bool {
        // SAFETY: 없는 창이면 실패할 뿐입니다.
        unsafe { PostMessageW(Some(HWND(self.0 as _)), WM_JOB, WPARAM(0), LPARAM(0)) }.is_ok()
    }
}

pub fn spawn(jobs: Receiver<Job>, on_click: OnClick) -> Result<Waker> {
    let (tx, ready) = sync_channel(1);
    std::thread::Builder::new()
        .name("menu".into())
        .spawn(move || match Ui::new(jobs, on_click) {
            Ok(ui) => {
                let _ = tx.send(Ok(ui.host.0 as isize));
                UI.with(|u| *u.borrow_mut() = Some(ui));
                pump();
                UI.with(|u| u.borrow_mut().take());
            }
            Err(e) => {
                let _ = tx.send(Err(e));
            }
        })
        .map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    ready
        .recv_timeout(Duration::from_secs(20))
        .map_err(|_| Error::new(E_FAIL, "the menu thread didn't start"))?
        .map(Waker)
}

fn pump() {
    let mut msg = MSG::default();
    // SAFETY: 이 스레드의 메시지 반복문.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // 창을 만들고 옮기고 앞으로 가져오는 호출은 메뉴를 빌려 쓰는 동안 여기로 돌아옵니다: 그것들은
    // DefWindowProc로 보내고, 놓치면 안 되는 것만 나중에 다시 봅니다.
    if msg == WM_ACTIVATE {
        // SAFETY: 우리 창에 보내는 메시지.
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_FRONT, WPARAM(0), LPARAM(0));
        }
    }
    if msg == WM_DESTROY {
        access::gone(hwnd);
    }
    let (handled, provider, events) = UI.with(|u| match u.try_borrow_mut() {
        Ok(mut u) => u.as_mut().map_or((None, None, Vec::new()), |ui| {
            if msg == WM_GETOBJECT && ui.access.ask(lparam) {
                // 처음 물었으면 이미 열린 메뉴도 알립니다: 답한 뒤에, 다음 메시지에서.
                ui.tell();
                // SAFETY: 우리 창에 보내는 메시지.
                let _ = unsafe { PostMessageW(Some(ui.host), WM_TELL, WPARAM(0), LPARAM(0)) };
                return (None, ui.access.provider(hwnd), Vec::new());
            }
            let handled = ui.message(hwnd, msg, wparam, lparam);
            ui.tell();
            (handled, None, ui.access.events())
        }),
        Err(_) => (None, None, Vec::new()),
    });
    // 화면 읽기 프로그램에 답하고 알리는 일은 빌려 쓰기를 마친 뒤에 합니다: 그 안에서 우리 창에 다시
    // 물을 수 있습니다.
    for event in events {
        event.raise();
    }
    if let Some(provider) = provider {
        // SAFETY: UI Automation이 청하는 대로 넘기는 그 창의 공급자.
        return unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &provider) };
    }
    // SAFETY: 기본 처리.
    handled.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
}

/// 그림을 그리는 것들: 처음 메뉴를 열 때 만들고 한동안 쓰지 않으면 놓습니다.
struct Stage {
    gfx: Gfx,
    compositor: Compositor,
}

impl Stage {
    fn new() -> Result<Stage> {
        let compositor = Compositor::new()?;
        Ok(Stage {
            gfx: Gfx::new(&compositor)?,
            compositor,
        })
    }
}

/// 열린 메뉴 한 단계.
struct Level {
    popup: Popup,
    entries: Vec<Entry>,
    layout: Layout,
    /// 메뉴가 화면보다 길 때 위로 밀려 올라간 거리.
    scroll: i32,
    hover: Option<usize>,
    pressed: Option<usize>,
    /// 글쇠로 옮겨 다니는 줄.
    focus: Option<usize>,
    /// 하위 메뉴를 연 줄.
    opened: Option<usize>,
}

/// 처음 연 메뉴와 거기서 뻗은 하위 메뉴들.
struct Chain {
    tag: u64,
    anchor: Anchor,
    screen: Screen,
    theme: Theme,
    back: Back,
    levels: Vec<Level>,
    /// 마지막 입력이 글쇠였습니다: 포커스 테두리를 보입니다.
    keyboard: bool,
    /// 열려고 기다리는 하위 메뉴 (단계, 줄)와, 그 하위 메뉴를 닫으려고 기다리는 단계.
    opening: Option<(usize, usize)>,
    closing: Option<usize>,
    drag: Option<Drag>,
}

/// 제목을 잡고 옮기는 중: 누른 곳과 그때 창들의 자리.
struct Drag {
    from: POINT,
    anchor: Anchor,
    at: Vec<(i32, i32)>,
}

struct Ui {
    host: HWND,
    _queue: DispatcherQueueController,
    jobs: Receiver<Job>,
    on_click: OnClick,
    stage: Option<Stage>,
    chain: Option<Chain>,
    /// 열린 한 줄 입력. 메뉴와 함께 열리지 않습니다.
    field: Option<Field>,
    /// 제목을 잡고 입력을 옮기는 중: 누른 곳과 그때 판의 자리.
    carried: Option<(POINT, (i32, i32))>,
    access: Access,
    /// 커서를 마지막으로 다시 켠 때 (GetTickCount64).
    lit_at: u64,
    /// 주인 창이 앞에 섰습니다: 물러나면 메뉴를 닫습니다.
    front: bool,
    /// 앞에 서지 못했을 때 바깥을 누르는지 보는 후크.
    hook: Option<HHOOK>,
}

fn cursor() -> POINT {
    let mut p = POINT::default();
    // SAFETY: 지역 변수에 대한 출력 포인터.
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

/// 지금 다루는 메시지가 생긴 때의 마우스 자리 (화면). 처리가 밀려도 누른 곳을 놓치지 않습니다.
fn message_point() -> POINT {
    // SAFETY: 평범한 조회.
    let v = unsafe { GetMessagePos() };
    POINT {
        x: i32::from(v as u16 as i16),
        y: i32::from((v >> 16) as u16 as i16),
    }
}

fn animations() -> bool {
    let mut on = BOOL(1);
    // SAFETY: 지역 변수에 대한 출력 포인터.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut on as *mut BOOL).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        );
    }
    on.as_bool()
}

/// 하위 메뉴를 열고 닫기까지 기다리는 시간 (ms): Windows의 메뉴와 같은 설정.
fn show_delay() -> u32 {
    let mut ms = 400u32;
    // SAFETY: 지역 변수에 대한 출력 포인터.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETMENUSHOWDELAY,
            0,
            Some((&mut ms as *mut u32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        );
    }
    ms
}

/// 커서가 깜빡이는 시간 (ms): 그 뒤로는 켜진 채 쉽니다.
fn caret_timeout() -> u64 {
    let mut ms = 5000u32;
    // SAFETY: 지역 변수에 대한 출력 포인터.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCARETTIMEOUT,
            0,
            Some((&mut ms as *mut u32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        );
    }
    ms.into()
}

/// 마우스가 창을 떠나면 WM_MOUSELEAVE가 오게 합니다.
fn track_leaving(hwnd: HWND) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // SAFETY: 우리 창.
    unsafe {
        let _ = TrackMouseEvent(&mut track);
    }
}

impl Level {
    /// 줄이 보이는 자리 (판의 왼쪽 위에서부터).
    fn slot(&self, row: usize) -> Rect {
        self.layout.rows[row].slot.moved(0, -self.scroll)
    }

    /// 화면의 점에 있는 줄 가운데 고를 수 있는 것. 줄 사이의 틈은 어느 줄도 아닙니다.
    fn row_on_screen(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x - self.popup.rect.x, y - self.popup.rect.y);
        let edge = self.layout.border;
        if y < edge || y >= self.popup.rect.h - edge {
            return None;
        }
        self.layout
            .rows
            .iter()
            .position(|p| p.fill.has(x, y + self.scroll))
            .filter(|i| self.entries[*i].live())
    }

    /// from에서 아래(또는 위)로 가며 처음 만나는 고를 수 있는 줄. 끝을 지나면 반대쪽에서 이어집니다.
    fn next(&self, from: Option<usize>, down: bool) -> Option<usize> {
        let n = self.entries.len();
        let step = |i: usize| if down { (i + 1) % n } else { (i + n - 1) % n };
        let mut at = match from {
            Some(i) => step(i),
            None if down => 0,
            None => n.checked_sub(1)?,
        };
        for _ in 0..n {
            if self.entries[at].live() {
                return Some(at);
            }
            at = step(at);
        }
        None
    }

    fn most_scroll(&self) -> i32 {
        (self.layout.size.1 - self.popup.rect.h).max(0)
    }

    /// 줄이 보이도록 밉니다.
    fn reveal(&mut self, row: usize) {
        let slot = self.layout.rows[row].slot;
        let (top, bottom) = (slot.y - self.layout.rows[0].slot.y, slot.bottom() + self.layout.rows[0].slot.y);
        let view = self.popup.rect.h;
        self.scroll = self.scroll.min(top).max(bottom - view).clamp(0, self.most_scroll());
    }
}

/// 메뉴 한 단계를 놓습니다.
fn lay_out(gfx: &Gfx, entries: &[Entry], screen: &Screen) -> Layout {
    let rows: Vec<Row> = entries
        .iter()
        .map(|e| match e.kind {
            Kind::Separator => Row::Separator,
            _ => Row::Item {
                text: gfx.measure(Face::Text, &e.text),
                indent: !e.heading(),
                chevron: e.sub_items().is_some(),
            },
        })
        .collect();
    let icons = entries.iter().any(|e| e.mark().is_some());
    layout::menu(&rows, icons, gfx.measure(Face::Mark, &CHEVRON_GLYPH.to_string()), screen.scale)
}

/// 한 단계의 그림: 테두리, 줄의 채움과 아이콘과 글, 구분선, 포커스 테두리.
fn paint(pen: &Pen, level: &Level, theme: &Theme, s: layout::Scale, framed: bool) -> Result<()> {
    let k = s.0 as f32;
    let size = (level.popup.rect.w, level.popup.rect.h);
    let edge = level.layout.border;
    pen.clip(Rect::new(edge, edge, size.0 - 2 * edge, size.1 - 2 * edge), || {
        for (i, (entry, place)) in level.entries.iter().zip(&level.layout.rows).enumerate() {
            let up = |p: (i32, i32)| (p.0, p.1 - level.scroll);
            let fill = place.fill.moved(0, -level.scroll);
            if fill.bottom() < 0 || fill.y > size.1 {
                continue;
            }
            if matches!(entry.kind, Kind::Separator) {
                pen.fill(fill, theme.separator);
                continue;
            }
            let opened = level.opened == Some(i);
            let pressed = level.pressed == Some(i) && !opened;
            let hot = opened || pressed || level.hover == Some(i);
            if hot {
                pen.fill_rounded(fill, ROW_RADIUS * k, if pressed { theme.pressed } else { theme.hover });
            }
            let (text, chevron) = match (entry.enabled, hot) {
                (false, _) => (theme.disabled, theme.disabled),
                (true, false) => (theme.text, theme.chevron),
                (true, true) if pressed => (theme.hot_text, theme.pressed_chevron),
                (true, true) => (theme.hot_text, theme.hot_chevron),
            };
            if let Some(mark) = entry.mark() {
                pen.line(Face::Icon, &mark.to_string(), up(place.icon), s, text)?;
            }
            pen.line(Face::Text, &entry.text, up(place.text), s, text)?;
            if entry.sub_items().is_some() {
                pen.line(Face::Mark, &CHEVRON_GLYPH.to_string(), up(place.chevron), s, chevron)?;
            }
            if framed && level.focus == Some(i) {
                let slot = place.slot.moved(0, -level.scroll);
                let thick = FOCUS.0 * k;
                let thin = thick + s.px(s.round(FOCUS.1)) as f32;
                pen.frame(slot, thick, thin, FOCUS_RADIUS * k, theme.focus.1);
                // 픽셀에 걸친 바깥선은 WinUI에서 반보다 조금 더 진합니다.
                let thick = if thick.fract() > 0.0 { thick + 0.1 } else { thick };
                pen.frame(slot, 0.0, thick, FOCUS_RADIUS * k, theme.focus.0);
            }
        }
        Ok(())
    })?;
    pen.frame(Rect::new(0, 0, size.0, size.1), 0.0, edge as f32, RADIUS * k, theme.border);
    Ok(())
}

impl Ui {
    fn new(jobs: Receiver<Job>, on_click: OnClick) -> Result<Ui> {
        // SAFETY: 이 스레드의 설정과 우리 창 클래스, 우리 창.
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            })?;
            let instance = GetModuleHandleW(None)?;
            for class in [HOST, CLASS] {
                RegisterClassExW(&WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(wndproc),
                    hInstance: instance.into(),
                    hCursor: LoadCursorW(None, IDC_ARROW)?,
                    lpszClassName: class,
                    ..Default::default()
                });
            }
            // 아무도 못 보는 창: 완전히 투명하고 마우스가 지나가며 작업 표시줄과 Alt+Tab에 나오지 않습니다.
            let host = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                HOST,
                w!("WirDrop"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            SetLayeredWindowAttributes(host, Default::default(), 0, LWA_ALPHA)?;
            // 메뉴에는 입력기가 끼어들지 않습니다: 한 줄 입력을 열 때만 켭니다.
            ime::enable(host, false);
            Ok(Ui {
                host,
                _queue: queue,
                jobs,
                on_click,
                stage: None,
                chain: None,
                field: None,
                carried: None,
                access: Access::new(host),
                lit_at: 0,
                front: false,
                hook: None,
            })
        }
    }

    fn message(&mut self, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        if hwnd != self.host {
            return if self.field.as_ref().is_some_and(|f| f.popup.hwnd == hwnd) {
                self.field_mouse(hwnd, msg)
            } else {
                self.popup_message(hwnd, msg)
            };
        }
        if self.field.is_some()
            && let Some(done) = self.field_message(msg, wparam, lparam)
        {
            return Some(done);
        }
        match msg {
            WM_JOB => {
                while let Ok(job) = self.jobs.try_recv() {
                    self.job(job);
                }
            }
            WM_FRONT => self.check_front(),
            WM_TELL => {}
            WM_ACT => self.act(wparam.0 as u32, lparam),
            WM_OUTSIDE => self.close(),
            WM_TIMER => self.tick(wparam.0),
            WM_KEYDOWN => self.key_down(VIRTUAL_KEY(wparam.0 as u16)),
            WM_KEYUP => self.key_up(VIRTUAL_KEY(wparam.0 as u16)),
            // Alt가 창 메뉴를 부르지 않게 하고, Alt+F4는 메뉴를 닫습니다.
            WM_SYSKEYDOWN if VIRTUAL_KEY(wparam.0 as u16) != VK_F4 => {}
            WM_MOUSEWHEEL => self.wheel((wparam.0 >> 16) as u16 as i16),
            WM_CLOSE => self.close(),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn job(&mut self, job: Job) {
        let done = match job {
            Job::Open { at, entries, tag } => self.open(at, entries, tag),
            Job::Update { tag, entries } => self.refill(tag, entries),
            Job::Close { tag } => {
                if tag != 0 && self.chain.as_ref().is_some_and(|c| c.tag == tag) {
                    self.close();
                }
                Ok(())
            }
            Job::Ask { x, y, ask } => self.ask(x, y, ask),
        };
        if let Err(e) = done {
            tracing::warn!("menu: {e}");
            self.close();
            if device_lost(&e) {
                self.stage = None;
            }
        }
    }

    /// 그림을 그리는 것들. 놓았으면 다시 만듭니다.
    fn stage(&mut self) -> Result<&Stage> {
        // SAFETY: 우리 창의 타이머.
        unsafe {
            let _ = KillTimer(Some(self.host), REST_TIMER);
        }
        if self.stage.is_none() {
            self.stage = Some(Stage::new()?);
        }
        self.stage.as_ref().ok_or_else(|| Error::from(E_FAIL))
    }

    // ---- 화면 읽기 프로그램 (access.rs)

    /// 열린 것의 사본을 맞춥니다. 듣는 쪽이 없으면 아무것도 하지 않습니다.
    fn tell(&mut self) {
        if !self.access.heard() {
            return;
        }
        let mut panels = Vec::new();
        for level in self.chain.iter().flat_map(|c| &c.levels) {
            let at = level.popup.rect;
            let items = level.entries.iter().enumerate().filter(|(_, e)| !matches!(e.kind, Kind::Separator));
            panels.push(Panel {
                hwnd: level.popup.hwnd.0 as isize,
                name: String::new(),
                rect: at,
                items: items
                    .map(|(row, e)| Item {
                        row,
                        name: e.text.clone(),
                        what: match e.kind {
                            Kind::Toggle(_, on) | Kind::Radio { checked: on, .. } => What::Toggle(on),
                            Kind::Sub(_) => What::Sub(level.opened == Some(row)),
                            _ => What::Item,
                        },
                        enabled: e.enabled,
                        rect: level.slot(row).moved(at.x, at.y),
                    })
                    .collect(),
                focus: level.focus,
            });
        }
        panels.extend(self.field.as_ref().map(Field::told));
        self.access.set(panels);
    }

    /// 화면 읽기 프로그램이 시킨 일.
    fn act(&mut self, panel: u32, lparam: LPARAM) {
        let Some(level) = self.access.level(panel) else { return };
        let (row, act) = Act::of(lparam);
        if let Some(field) = &mut self.field {
            if let Some(value) = self.access.value().filter(|_| act == Act::Write) {
                field.edit.clear();
                field.edit.paste(&value);
                self.reply(Reply::Changed);
            }
            return;
        }
        match act {
            Act::Press => self.choose(level, row),
            Act::Collapse => self.close_below(level),
            Act::Focus => {
                if let Some(l) = self.chain.as_mut().and_then(|c| c.levels.get_mut(level)) {
                    l.focus = Some(row);
                    l.reveal(row);
                    self.redraw(level);
                }
            }
            Act::Write => {}
        }
    }

    // ---- 열고 닫기

    fn open(&mut self, at: At, entries: Vec<Entry>, tag: u64) -> Result<()> {
        self.close();
        if entries.is_empty() {
            return Ok(());
        }
        let (At::Point(x, y) | At::Centre(x, y)) = at;
        let screen = screen_at(x, y);
        let stage = self.stage()?;
        let layout = lay_out(&stage.gfx, &entries, &screen);
        let anchor = match at {
            At::Point(..) => corner(x, y, &screen),
            At::Centre(..) => {
                let row = layout.rows.iter().map(|r| r.slot.h).max().unwrap_or(0);
                centre(x, y, layout.size, 2 * row, screen.work)
            }
        };
        let theme = Theme::now();
        let back = if !theme.contrast && acrylic::allowed() {
            Back::Acrylic
        } else {
            Back::Solid(theme.fallback)
        };
        self.chain = Some(Chain {
            tag,
            anchor,
            screen,
            theme,
            back,
            levels: Vec::new(),
            keyboard: false,
            opening: None,
            closing: None,
            drag: None,
        });
        // 열기 전에 앞에 섭니다: 글쇠는 이 창으로 오고, 다른 곳을 누르면 이 창이 물러납니다. 트레이
        // 아이콘을 누르면 이 프로세스가 앞에 설 수 있고, Windows가 거절해도 메뉴는 열립니다.
        self.take_front(x, y);
        let rect = anchor.place(layout.size, &screen);
        self.push(entries, layout, rect, if anchor.up { ROOT_SLIDE } else { -ROOT_SLIDE })
    }

    /// 한 줄 입력을 엽니다.
    fn ask(&mut self, x: i32, y: i32, ask: Question) -> Result<()> {
        self.close();
        let screen = screen_at(x, y);
        let theme = Theme::now();
        let grain = !theme.contrast && acrylic::allowed();
        let stage = self.stage()?;
        let field = Field::new(&stage.compositor, &stage.gfx, (x, y), &screen, theme, grain, ask)?;
        self.field = Some(field);
        self.take_front(x, y);
        ime::enable(self.host, true);
        self.changed()?;
        match &self.field {
            Some(field) => field.show(animations()),
            None => Ok(()),
        }
    }

    /// 한 단계를 더 엽니다. slide는 미끄러져 오기 시작하는 곳 ([Popup::show]).
    fn push(&mut self, entries: Vec<Entry>, layout: Layout, rect: Rect, slide: f32) -> Result<()> {
        let (Some(stage), Some(chain)) = (&self.stage, &mut self.chain) else {
            return Ok(());
        };
        let depth = chain.levels.len();
        let mut popup = Popup::new(&stage.compositor, &stage.gfx, &chain.theme, chain.back, depth, chain.screen.scale)?;
        popup.place(rect)?;
        let mut level = Level {
            popup,
            entries,
            layout,
            scroll: 0,
            hover: None,
            pressed: None,
            focus: None,
            opened: None,
        };
        level.focus = level.next(None, true);
        chain.levels.push(level);
        self.repaint(depth)?;
        if let Some(chain) = &self.chain {
            chain.levels[depth]
                .popup
                .show(if animations() { Entrance::Slide(slide) } else { Entrance::None })?;
        }
        Ok(())
    }

    fn close(&mut self) {
        self.release_front();
        self.carried = None;
        if self.field.take().is_some() {
            ime::enable(self.host, false);
            // SAFETY: 우리 창의 타이머들.
            unsafe {
                let _ = KillTimer(Some(self.host), BLINK_TIMER);
                SetTimer(Some(self.host), REST_TIMER, REST, None);
            }
        }
        if self.chain.take().is_some() {
            // SAFETY: 우리 창과 그 타이머들.
            unsafe {
                let _ = KillTimer(Some(self.host), OPEN_TIMER);
                let _ = KillTimer(Some(self.host), CLOSE_TIMER);
                SetTimer(Some(self.host), REST_TIMER, REST, None);
            }
        }
    }

    /// 단계 level의 하위 메뉴와 그 아래를 모두 닫습니다.
    fn close_below(&mut self, level: usize) {
        let Some(chain) = &mut self.chain else { return };
        if chain.levels.len() <= level + 1 {
            return;
        }
        chain.levels.truncate(level + 1);
        chain.levels[level].opened = None;
        chain.closing = None;
        chain.opening = chain.opening.filter(|(l, _)| *l <= level);
        self.redraw(level);
    }

    /// 단계 level의 줄 row가 여는 하위 메뉴를 바로 엽니다.
    fn open_sub(&mut self, level: usize, row: usize) {
        let Some(chain) = &mut self.chain else { return };
        chain.opening = None;
        if chain.levels.get(level).is_none_or(|l| l.opened == Some(row)) {
            return;
        }
        self.close_below(level);
        let opened = (|| -> Result<()> {
            let (Some(stage), Some(chain)) = (&self.stage, &mut self.chain) else {
                return Ok(());
            };
            let parent = &mut chain.levels[level];
            let Some(items) = parent.entries[row].sub_items().filter(|i| !i.is_empty()) else {
                return Ok(());
            };
            let entries = items.to_vec();
            let layout = lay_out(&stage.gfx, &entries, &chain.screen);
            let owner = parent.slot(row).moved(parent.popup.rect.x, parent.popup.rect.y);
            let (rect, up) = beside(owner, layout.size, &chain.screen);
            parent.opened = Some(row);
            self.push(entries, layout, rect, if up { SUB_SLIDE } else { -SUB_SLIDE })?;
            self.repaint(level)
        })();
        if let Err(e) = opened {
            tracing::warn!("menu: {e}");
            self.close();
        }
    }

    /// 열린 메뉴가 보여 주는 것을 바꿉니다. 그 메뉴가 닫혔거나 다른 것이 열렸으면 아무것도 하지
    /// 않습니다.
    fn refill(&mut self, tag: u64, entries: Vec<Entry>) -> Result<()> {
        if tag == 0 || entries.is_empty() || self.chain.as_ref().is_none_or(|c| c.tag != tag) {
            return Ok(());
        }
        self.close_below(0);
        let (Some(stage), Some(chain)) = (&self.stage, &mut self.chain) else {
            return Ok(());
        };
        let layout = lay_out(&stage.gfx, &entries, &chain.screen);
        let rect = chain.anchor.place(layout.size, &chain.screen);
        let level = &mut chain.levels[0];
        level.popup.place(rect)?;
        level.entries = entries;
        level.layout = layout;
        level.scroll = level.scroll.min(level.most_scroll());
        level.pressed = None;
        // 글쇠로 고르던 줄은 사라졌습니다: 다음 화살표가 첫 줄(위로는 끝 줄)부터 다시 고릅니다.
        level.focus = None;
        // 줄이 바뀌면 멈춰 있는 마우스 아래의 것도 바뀝니다.
        let p = cursor();
        level.hover = level.row_on_screen(p.x, p.y);
        self.repaint(0)
    }

    // ---- 앞에 서기

    fn take_front(&mut self, x: i32, y: i32) {
        // SAFETY: 우리 창.
        unsafe {
            let _ = SetWindowPos(self.host, Some(HWND_TOPMOST), x, y, 1, 1, SWP_NOACTIVATE);
            let _ = ShowWindow(self.host, SW_SHOWNOACTIVATE);
            let _ = SetForegroundWindow(self.host);
            self.front = GetForegroundWindow() == self.host;
            if !self.front {
                self.hook = SetWindowsHookExW(WH_MOUSE_LL, Some(outside), Some(GetModuleHandleW(None).unwrap_or_default().into()), 0).ok();
            }
            // 마지막 입력이 글쇠였으면 Windows가 새로 앞에 선 창에 포커스를 보이라고 합니다.
            SendMessageW(self.host, WM_CHANGEUISTATE, Some(WPARAM(UIS_INITIALIZE as usize)), None);
            let hidden = SendMessageW(self.host, WM_QUERYUISTATE, None, None).0 as u32 & UISF_HIDEFOCUS != 0;
            if let Some(chain) = &mut self.chain {
                chain.keyboard = !hidden;
            }
        }
    }

    fn release_front(&mut self) {
        self.front = false;
        // SAFETY: 우리가 건 후크와 우리 창.
        unsafe {
            if let Some(hook) = self.hook.take() {
                let _ = UnhookWindowsHookEx(hook);
            }
            let _ = ShowWindow(self.host, SW_HIDE);
        }
    }

    fn check_front(&mut self) {
        // SAFETY: 평범한 조회.
        let front = unsafe { GetForegroundWindow() } == self.host;
        if self.front && !front {
            self.close();
        }
        self.front = front;
    }

    // ---- 그리기

    fn repaint(&mut self, level: usize) -> Result<()> {
        let (Some(stage), Some(chain)) = (&self.stage, &mut self.chain) else {
            return Ok(());
        };
        let deepest = chain.levels.len().saturating_sub(1);
        let (theme, scale) = (chain.theme, chain.screen.scale);
        // 포커스 테두리는 글쇠를 받는 가장 깊은 메뉴에만 있습니다.
        let framed = chain.keyboard && level == deepest;
        let Some(level) = chain.levels.get_mut(level) else { return Ok(()) };
        level.paint(&stage.gfx, |pen, level| paint(pen, level, &theme, scale, framed))
    }

    /// 다시 그리다 실패하면 메뉴를 닫습니다 (그림 장치를 잃음).
    fn redraw(&mut self, level: usize) {
        if let Err(e) = self.repaint(level) {
            tracing::warn!("menu: {e}");
            self.close();
            self.stage = None;
        }
    }

    // ---- 마우스

    fn popup_message(&mut self, hwnd: HWND, msg: u32) -> Option<LRESULT> {
        if msg == WM_MOUSEACTIVATE {
            return Some(LRESULT(MA_NOACTIVATE as isize));
        }
        let chain = self.chain.as_ref()?;
        chain.levels.iter().find(|l| l.popup.hwnd == hwnd)?;
        // 단추를 누르고 있으면 다른 창 위의 움직임도 누른 창으로 오므로, 화면의 자리로 어느 메뉴인지
        // 찾습니다. 그림자 위는 어느 메뉴도 아닙니다.
        let at = message_point();
        let level = chain.levels.iter().rposition(|l| l.popup.rect.has(at.x, at.y));
        let row = level.and_then(|l| chain.levels[l].row_on_screen(at.x, at.y));
        match msg {
            WM_MOUSEMOVE => {
                if chain.drag.is_some() {
                    self.dragging();
                    return Some(LRESULT(0));
                }
                track_leaving(hwnd);
                self.pointer(level, row);
            }
            WM_MOUSELEAVE => {
                let p = cursor();
                if !chain.levels.iter().any(|l| l.popup.rect.has(p.x, p.y)) {
                    self.pointer(None, None);
                }
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN if level.is_none() => self.close(),
            WM_LBUTTONDOWN => {
                let level = level?;
                if self.grabbed(level, at.y) {
                    self.grab();
                } else if let Some(chain) = &mut self.chain {
                    chain.levels[level].pressed = row;
                    self.redraw(level);
                }
                // SAFETY: 우리 창.
                unsafe { SetCapture(hwnd) };
            }
            WM_LBUTTONUP => {
                let dragged = chain.drag.is_some();
                // SAFETY: 우리가 잡은 마우스. WM_CAPTURECHANGED가 이 안에서 오므로 끌기도 여기서 끝냅니다.
                unsafe {
                    let _ = ReleaseCapture();
                }
                let chain = self.chain.as_mut()?;
                chain.drag = None;
                let level = level.filter(|_| !dragged)?;
                let pressed = chain.levels[level].pressed.take();
                match row.filter(|r| pressed == Some(*r)) {
                    Some(row) => {
                        chain.levels[level].focus = Some(row);
                        chain.keyboard = false;
                        self.choose(level, row);
                    }
                    None => self.redraw(level),
                }
            }
            // 다른 창이 마우스를 가져갔습니다.
            WM_CAPTURECHANGED => {
                let chain = self.chain.as_mut()?;
                chain.drag = None;
                for l in &mut chain.levels {
                    l.pressed = None;
                }
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    /// 마우스가 단계 level의 줄 row에 있습니다 (None이면 메뉴 밖, 줄이 아닌 곳). 다른 단계에서는
    /// 떠난 것입니다.
    fn pointer(&mut self, level: Option<usize>, row: Option<usize>) {
        for l in 0..self.chain.as_ref().map_or(0, |c| c.levels.len()) {
            let here = level == Some(l);
            self.pointed(l, row.filter(|_| here), here);
        }
    }

    /// 마우스가 단계 level의 줄 row에 있습니다 (None이면 줄이 아닌 곳). inside는 판 안인지.
    fn pointed(&mut self, level: usize, row: Option<usize>, inside: bool) {
        let Some(chain) = &mut self.chain else { return };
        let (cancel, start) = (
            |timer| {
                // SAFETY: 우리 창의 타이머.
                unsafe {
                    let _ = KillTimer(Some(self.host), timer);
                }
            },
            |timer| {
                // SAFETY: 우리 창의 타이머.
                unsafe { SetTimer(Some(self.host), timer, show_delay(), None) };
            },
        );
        // 하위 메뉴 안에 들어왔습니다: 그것을 닫으려던 것을 그만둡니다.
        if inside && chain.closing.is_some_and(|l| l < level) {
            chain.closing = None;
            cancel(CLOSE_TIMER);
        }
        let was = chain.levels[level].hover;
        if was == row {
            return;
        }
        let opened = chain.levels[level].opened;
        chain.levels[level].hover = row;
        if chain.levels[level].pressed.is_some_and(|p| Some(p) != row) {
            chain.levels[level].pressed = None;
        }
        // 떠난 줄: 열려던 하위 메뉴를 그만두고, 처음 메뉴라면 열린 하위 메뉴도 곧 닫습니다.
        if was.is_some() && chain.opening.is_some_and(|(l, _)| l == level) {
            chain.opening = None;
            cancel(OPEN_TIMER);
        }
        let over_sub = {
            let p = cursor();
            chain.levels[level + 1..].iter().any(|l| l.popup.rect.has(p.x, p.y))
        };
        if was.is_some() && was == opened && level == 0 && !over_sub {
            chain.closing = Some(level);
            start(CLOSE_TIMER);
        }
        // 들어온 줄: 하위 메뉴가 있으면 조금 뒤에 열고, 없으면 열려 있던 하위 메뉴를 조금 뒤에 닫습니다.
        if let Some(row) = row {
            if chain.levels[level].entries[row].sub_items().is_some() {
                if opened == Some(row) && chain.closing == Some(level) {
                    chain.closing = None;
                    cancel(CLOSE_TIMER);
                }
                chain.opening = Some((level, row));
                start(OPEN_TIMER);
            } else if opened.is_some() {
                chain.closing = Some(level);
                start(CLOSE_TIMER);
            }
        }
        self.redraw(level);
    }

    fn tick(&mut self, timer: usize) {
        // SAFETY: 우리 창의 타이머.
        unsafe {
            let _ = KillTimer(Some(self.host), timer);
        }
        match timer {
            REST_TIMER if self.chain.is_none() && self.field.is_none() => self.stage = None,
            OPEN_TIMER => {
                if let Some(chain) = &mut self.chain
                    && let Some((level, row)) = chain.opening.take()
                {
                    // 포커스는 새 메뉴로 가고, 마우스로 열었으므로 테두리는 보이지 않습니다.
                    if chain.levels[level].opened != Some(row) {
                        chain.keyboard = false;
                    }
                    self.open_sub(level, row);
                }
            }
            CLOSE_TIMER => {
                if let Some(level) = self.chain.as_mut().and_then(|c| c.closing.take()) {
                    self.close_below(level);
                }
            }
            _ => {}
        }
    }

    /// 화면보다 긴 메뉴를 휠로 밉니다.
    fn wheel(&mut self, by: i16) {
        let p = cursor();
        let Some(chain) = &mut self.chain else { return };
        let Some(level) = chain.levels.iter().rposition(|l| l.popup.rect.has(p.x, p.y)) else {
            return;
        };
        let step = chain.screen.scale.px(WHEEL * f32::from(by) / 120.0);
        let l = &mut chain.levels[level];
        let to = (l.scroll - step).clamp(0, l.most_scroll());
        if to != l.scroll {
            l.scroll = to;
            l.hover = l.row_on_screen(p.x, p.y);
            self.close_below(level);
            self.redraw(level);
        }
    }

    // ---- 옮기기

    /// 메뉴를 잡아 옮기는 곳인지: 손잡이인 첫 줄과 그 아래 구분선. y는 화면에서의 자리.
    fn grabbed(&self, level: usize, y: i32) -> bool {
        let Some(root) = self.chain.as_ref().and_then(|c| c.levels.first()) else {
            return false;
        };
        let rows = &root.layout.rows;
        let reach = match root.entries.get(1).map(|e| &e.kind) {
            Some(Kind::Separator) => rows[1].slot.bottom(),
            _ => rows[0].slot.bottom(),
        };
        level == 0 && root.entries[0].handle && y < root.popup.rect.y + reach - root.scroll
    }

    fn grab(&mut self) {
        let Some(chain) = &mut self.chain else { return };
        chain.drag = Some(Drag {
            from: message_point(),
            anchor: chain.anchor,
            at: chain.levels.iter().map(|l| (l.popup.rect.x, l.popup.rect.y)).collect(),
        });
    }

    /// 열린 메뉴들을 포인터가 끌고 다닙니다. 기준점도 함께 가므로, 바뀌는 목록도 옮긴 자리에
    /// 머뭅니다.
    fn dragging(&mut self) {
        let Some(chain) = &mut self.chain else { return };
        let Some(drag) = &chain.drag else { return };
        let p = message_point();
        let (dx, dy) = (p.x - drag.from.x, p.y - drag.from.y);
        for (level, (x, y)) in chain.levels.iter_mut().zip(&drag.at) {
            level.popup.shift(x + dx, y + dy);
        }
        chain.anchor.x = drag.anchor.x + dx;
        chain.anchor.y = drag.anchor.y + dy;
        // 하위 메뉴와 바뀐 목록은 지금 있는 화면에 맞춥니다 (크기는 연 화면의 것 그대로).
        chain.screen = Screen {
            scale: chain.screen.scale,
            ..screen_at(p.x, p.y)
        };
    }

    // ---- 한 줄 입력

    /// 글이나 커서가 바뀌었습니다: 커서를 켜고 다시 그리고, 입력기에게 커서의 자리를 알립니다.
    fn changed(&mut self) -> Result<()> {
        let (Some(stage), Some(field)) = (&self.stage, &mut self.field) else {
            return Ok(());
        };
        field.lit = true;
        field.fit(&stage.gfx)?;
        field.paint(&stage.gfx)?;
        // SAFETY: 평범한 조회와 우리 창의 타이머.
        unsafe {
            self.lit_at = GetTickCount64();
            let blink = GetCaretBlinkTime();
            if blink != INFINITE {
                SetTimer(Some(self.host), BLINK_TIMER, BLINK_AFTER + blink, None);
            }
        }
        ime::place(self.host, field.caret_on_screen(&stage.gfx), field.input_on_screen());
        Ok(())
    }

    fn blink(&mut self) {
        let (Some(stage), Some(field)) = (&self.stage, &mut self.field) else {
            return;
        };
        // SAFETY: 평범한 조회와 우리 창의 타이머.
        let tired = unsafe { GetTickCount64() - self.lit_at > caret_timeout() };
        field.lit = tired || !field.lit;
        // SAFETY: 우리 창의 타이머.
        unsafe {
            if tired {
                let _ = KillTimer(Some(self.host), BLINK_TIMER);
            } else {
                SetTimer(Some(self.host), BLINK_TIMER, GetCaretBlinkTime(), None);
            }
        }
        if let Err(e) = field.paint(&stage.gfx) {
            self.broken(&e);
        }
    }

    /// 그리다 실패했습니다 (그림 장치를 잃음): 닫습니다.
    fn broken(&mut self, e: &Error) {
        tracing::warn!("menu: {e}");
        self.close();
        self.stage = None;
    }

    fn reply(&mut self, reply: Reply) {
        let done = match reply {
            Reply::Nothing => Ok(()),
            Reply::Redraw => match (&self.stage, &mut self.field) {
                (Some(stage), Some(field)) => field.paint(&stage.gfx),
                _ => Ok(()),
            },
            Reply::Changed => self.changed(),
            Reply::Close => {
                self.close();
                Ok(())
            }
            Reply::Done => {
                let answer = self.field.as_mut().and_then(Field::answer);
                self.close();
                if let Some((on_done, text)) = answer {
                    on_done(text);
                }
                Ok(())
            }
        };
        if let Err(e) = done {
            self.broken(&e);
        }
    }

    /// 입력이 열려 있는 동안 주인 창에 온 글쇠와 입력기의 메시지.
    fn field_message(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let (stage, field) = (self.stage.as_ref()?, self.field.as_mut()?);
        let reply = match msg {
            WM_KEYDOWN => field.key(VIRTUAL_KEY(wparam.0 as u16), &stage.gfx, self.host),
            WM_CHAR => field.typed(wparam.0 as u16),
            WM_TIMER if wparam.0 == BLINK_TIMER => {
                self.blink();
                Reply::Nothing
            }
            // 조합 중인 글자는 우리가 상자 안에 그립니다: 입력기의 창은 띄우지 않습니다.
            WM_IME_SETCONTEXT => {
                let shown = LPARAM(lparam.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize));
                // SAFETY: 기본 처리.
                return Some(unsafe { DefWindowProcW(self.host, msg, wparam, shown) });
            }
            WM_IME_STARTCOMPOSITION => Reply::Changed,
            WM_IME_COMPOSITION => {
                ime::composition(self.host, lparam, &mut field.edit);
                Reply::Changed
            }
            WM_IME_ENDCOMPOSITION => {
                field.edit.compose_end();
                Reply::Changed
            }
            _ => return None,
        };
        self.reply(reply);
        Some(LRESULT(0))
    }

    fn field_mouse(&mut self, hwnd: HWND, msg: u32) -> Option<LRESULT> {
        let p = message_point();
        let (stage, field) = (self.stage.as_ref()?, self.field.as_mut()?);
        let reply = match msg {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_SETCURSOR if field.over_text(p) => {
                // SAFETY: Windows의 마우스 모양.
                unsafe { SetCursor(LoadCursorW(None, IDC_IBEAM).ok()) };
                return Some(LRESULT(1));
            }
            WM_MOUSEMOVE => {
                if let Some((from, at)) = self.carried {
                    field.popup.shift(at.0 + p.x - from.x, at.1 + p.y - from.y);
                    ime::place(self.host, field.caret_on_screen(&stage.gfx), field.input_on_screen());
                    return Some(LRESULT(0));
                }
                track_leaving(hwnd);
                field.moved(p, &stage.gfx)
            }
            WM_MOUSELEAVE => field.left(),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN if !field.popup.rect.has(p.x, p.y) => Reply::Close,
            WM_LBUTTONDOWN => {
                if field.grabbed(p) {
                    self.carried = Some((p, (field.popup.rect.x, field.popup.rect.y)));
                }
                let reply = field.press(p, &stage.gfx);
                // SAFETY: 우리 창들. 앞에 서지 못했었다면 이 누르기로 설 수 있습니다.
                unsafe {
                    SetCapture(hwnd);
                    if !self.front {
                        let _ = SetForegroundWindow(self.host);
                    }
                }
                reply
            }
            WM_LBUTTONUP => {
                let reply = field.release(p);
                self.carried = None;
                // SAFETY: 우리가 잡은 마우스.
                unsafe {
                    let _ = ReleaseCapture();
                }
                reply
            }
            WM_CAPTURECHANGED => {
                field.lost_mouse();
                self.carried = None;
                Reply::Nothing
            }
            _ => return None,
        };
        self.reply(reply);
        Some(LRESULT(0))
    }

    // ---- 글쇠

    fn key_down(&mut self, key: VIRTUAL_KEY) {
        let Some(chain) = &mut self.chain else { return };
        let Some(level) = chain.levels.len().checked_sub(1) else { return };
        let l = &mut chain.levels[level];
        let choosing = key == VK_SPACE || key == VK_RETURN;
        if !choosing {
            l.pressed = None;
        }
        match key {
            VK_UP | VK_DOWN => {
                chain.keyboard = true;
                l.focus = l.next(l.focus, key == VK_DOWN);
                if let Some(row) = l.focus {
                    l.reveal(row);
                }
                self.redraw(level);
            }
            VK_LEFT | VK_ESCAPE if level > 0 => {
                chain.keyboard = true;
                self.close_below(level - 1);
            }
            VK_ESCAPE => self.close(),
            VK_RIGHT | VK_SPACE | VK_RETURN => {
                let Some(row) = l.focus else { return };
                if l.entries[row].sub_items().is_some() {
                    chain.keyboard = true;
                    self.open_sub(level, row);
                } else if choosing {
                    chain.keyboard = true;
                    l.pressed = Some(row);
                    self.redraw(level);
                }
            }
            _ => {}
        }
    }

    fn key_up(&mut self, key: VIRTUAL_KEY) {
        if key != VK_SPACE && key != VK_RETURN {
            return;
        }
        let Some(chain) = &mut self.chain else { return };
        let Some(level) = chain.levels.len().checked_sub(1) else { return };
        if let Some(row) = chain.levels[level].pressed.take() {
            self.choose(level, row);
        }
    }

    /// 줄을 골랐습니다: 하위 메뉴면 열고, 아니면 메뉴를 닫고 알립니다.
    fn choose(&mut self, level: usize, row: usize) {
        let Some(chain) = &self.chain else { return };
        let Some(entry) = chain.levels.get(level).and_then(|l| l.entries.get(row)) else {
            return;
        };
        if entry.sub_items().is_some() {
            // SAFETY: 우리 창의 타이머.
            unsafe {
                let _ = KillTimer(Some(self.host), OPEN_TIMER);
            }
            self.open_sub(level, row);
            return;
        }
        let key = entry.key().to_string();
        self.close();
        if !key.is_empty() {
            (self.on_click)(key);
        }
    }
}

impl Level {
    fn paint(&mut self, gfx: &Gfx, draw: impl FnOnce(&Pen, &Level) -> Result<()>) -> Result<()> {
        let surface = self.popup.canvas(gfx)?;
        gfx.draw(&surface, |pen| draw(pen, self))
    }
}

/// 주인 창이 앞에 서지 못한 동안 메뉴 밖을 누르는지 봅니다.
unsafe extern "system" fn outside(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wparam.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        // SAFETY: 저수준 마우스 후크의 lparam은 그것을 가리킵니다.
        let p = unsafe { (*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::MSLLHOOKSTRUCT)).pt };
        // SAFETY: 평범한 조회.
        let under = unsafe { WindowFromPoint(p) };
        UI.with(|u| {
            let Ok(u) = u.try_borrow() else { return };
            let Some(ui) = u.as_ref() else { return };
            let field = ui.field.as_ref().map(|f| &f.popup);
            let ours = ui
                .chain
                .iter()
                .flat_map(|c| &c.levels)
                .map(|l| &l.popup)
                .chain(field)
                .any(|p| p.hwnd == under);
            if !ours {
                // SAFETY: 우리 창에 보내는 메시지.
                unsafe {
                    let _ = PostMessageW(Some(ui.host), WM_OUTSIDE, WPARAM(0), LPARAM(0));
                }
            }
        });
    }
    // SAFETY: 이벤트를 넘깁니다.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
