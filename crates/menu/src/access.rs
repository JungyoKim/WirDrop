//! UI Automation으로 화면 읽기 프로그램에 보이는 메뉴: 판마다 조각 루트(메뉴, 한 줄 입력은 판)가
//! 있고 그 자식은 줄들입니다. 줄은 고르고(Invoke) 켜고 끄고(Toggle) 펼칠(ExpandCollapse) 수 있으며,
//! 입력 상자는 글을 알려 줍니다(Value). 키보드는 보이지 않는 주인 창이 받으므로, 주인 창의
//! 공급자가 지금 고른 줄을 가리킵니다.
//!
//! UI Automation은 자기 스레드에서 물으므로 열린 것의 사본([State])을 읽고, 시키는 일은 주인 창에
//! 메시지([WM_ACT])로 보냅니다. 아무도 묻지 않으면 사본도 만들지 않습니다.
// UI Automation의 상수들, 이름 그대로.
#![allow(non_upper_case_globals)]
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{E_OUTOFMEMORY, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::{BOOL, BSTR, Error, HRESULT, IUnknown, IUnknownImpl, Interface, PCWSTR, Result, implement};

use crate::layout::Rect;

/// 화면 읽기 프로그램이 시킨 일: wparam은 판의 id, lparam은 줄 번호와 그 위 16비트의 [Act].
pub const WM_ACT: u32 = WM_APP + 4;
/// 요소가 사라졌습니다 (메뉴가 닫히거나 바뀌었습니다).
const ELEMENT_NOT_AVAILABLE: HRESULT = HRESULT(0x8004_0201_u32 as i32);
const ELEMENT_NOT_ENABLED: HRESULT = HRESULT(0x8004_0200_u32 as i32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// 누르기, 펼치기.
    Press = 0,
    Focus = 1,
    Collapse = 2,
    /// [Access::value]가 준 글로 바꾸기.
    Write = 3,
}

impl Act {
    /// WM_ACT의 lparam에서: 줄과 할 일.
    pub fn of(lparam: LPARAM) -> (usize, Act) {
        let act = match lparam.0 >> 16 {
            0 => Act::Press,
            1 => Act::Focus,
            2 => Act::Collapse,
            _ => Act::Write,
        };
        ((lparam.0 & 0xffff) as usize, act)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Item,
    Toggle(bool),
    /// 하위 메뉴가 열려 있는지.
    Sub(bool),
    Edit {
        value: String,
        hint: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// 메뉴에서의 줄 번호 (구분선도 셉니다).
    pub row: usize,
    pub name: String,
    pub what: What,
    pub enabled: bool,
    /// 화면에서의 자리.
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub hwnd: isize,
    pub name: String,
    pub rect: Rect,
    pub items: Vec<Item>,
    /// 키보드가 있는 줄.
    pub focus: Option<usize>,
}

impl Panel {
    /// 같은 줄들이 있는지: 줄이 바뀌면 그 전의 요소는 사라진 것입니다.
    fn alike(&self, other: &Panel) -> bool {
        self.hwnd == other.hwnd && self.items.len() == other.items.len() && self.items.iter().zip(&other.items).all(|(a, b)| a.name == b.name)
    }

    fn focused(&self) -> Option<&Item> {
        self.items.iter().find(|i| Some(i.row) == self.focus)
    }

    fn edits(&self) -> bool {
        self.items.iter().any(|i| matches!(i.what, What::Edit { .. }))
    }
}

#[derive(Default)]
struct State {
    host: isize,
    /// 처음 메뉴부터 가장 깊은 하위 메뉴까지, 판마다의 id와 함께.
    panels: Vec<(u32, Panel)>,
    /// 화면 읽기 프로그램이 입력 상자에 넣으라고 한 글.
    value: Option<String>,
}

impl State {
    fn panel(&self, id: u32) -> Option<&Panel> {
        self.panels.iter().find(|(i, _)| *i == id).map(|(_, p)| p)
    }
}

type Shared = Arc<Mutex<State>>;

/// 화면 읽기 프로그램에 알릴 일. 듣는 쪽이 곧바로 우리 창에 물을 수 있어, 메뉴를 다 다룬 뒤에
/// [Event::raise]합니다.
pub enum Event {
    Plain(IRawElementProviderSimple, UIA_EVENT_ID),
    Rows(IRawElementProviderSimple),
    Value(IRawElementProviderSimple, String),
}

impl Event {
    pub fn raise(self) {
        // SAFETY: 우리 공급자를 넘기는 평범한 호출.
        let _ = unsafe {
            match self {
                Event::Plain(provider, id) => UiaRaiseAutomationEvent(&provider, id),
                Event::Rows(provider) => UiaRaiseStructureChangedEvent(&provider, StructureChangeType_ChildrenInvalidated, std::ptr::null_mut(), 0),
                Event::Value(provider, value) => {
                    let new = VARIANT::from(BSTR::from(value));
                    UiaRaiseAutomationPropertyChangedEvent(&provider, UIA_ValueValuePropertyId, &VARIANT::default(), &new)
                }
            }
        };
    }
}

/// 누가 물은 적이 있습니다: 그때부터 사본을 맞춰 둡니다.
static ASKED: AtomicBool = AtomicBool::new(false);

/// WM_DESTROY: UI Automation이 쥐고 있던 그 창의 공급자를 놓게 합니다.
pub fn gone(hwnd: HWND) {
    if ASKED.load(Relaxed) {
        // SAFETY: 없어지는 우리 창. 공급자가 없으면 놓으라는 뜻입니다.
        unsafe {
            UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None);
        }
    }
}

/// 메뉴 스레드의 접근성.
pub struct Access {
    state: Shared,
    next: u32,
    events: Vec<Event>,
}

impl Access {
    pub fn new(host: HWND) -> Access {
        Access {
            state: Arc::new(Mutex::new(State {
                host: host.0 as isize,
                ..State::default()
            })),
            next: 0,
            events: Vec::new(),
        }
    }

    /// 듣는 쪽이 있는지.
    pub fn heard(&self) -> bool {
        // SAFETY: 평범한 조회.
        ASKED.load(Relaxed) || unsafe { UiaClientsAreListening() }.as_bool()
    }

    /// WM_GETOBJECT: UI Automation이 물었으면 그 창의 공급자. 사본은 부르는 쪽이 먼저 맞춥니다.
    pub fn provider(&self, hwnd: HWND) -> Option<IRawElementProviderSimple> {
        let state = self.state.lock().unwrap();
        let hwnd = hwnd.0 as isize;
        let id = match state.panels.iter().find(|(_, p)| p.hwnd == hwnd) {
            Some((id, _)) => Some(*id),
            None if hwnd == state.host => None,
            None => return None,
        };
        Some(self.root(id))
    }

    /// UI Automation의 물음인지. 그렇다면 이제부터 사본을 맞춰 둡니다.
    pub fn ask(&self, lparam: LPARAM) -> bool {
        let uia = lparam.0 as i32 == UiaRootObjectId;
        ASKED.fetch_or(uia, Relaxed);
        uia
    }

    fn root(&self, panel: Option<u32>) -> IRawElementProviderSimple {
        Root {
            state: self.state.clone(),
            panel,
        }
        .into()
    }

    fn child(&self, panel: u32, row: usize) -> IRawElementProviderSimple {
        Child {
            state: self.state.clone(),
            panel,
            row,
        }
        .into()
    }

    /// 지금 열린 것. 바뀐 만큼 알릴 일이 쌓입니다.
    pub fn set(&mut self, panels: Vec<Panel>) {
        let old = std::mem::take(&mut self.state.lock().unwrap().panels);
        if old.len() == panels.len() && old.iter().zip(&panels).all(|((_, a), b)| a == b) {
            self.state.lock().unwrap().panels = old;
            return;
        }
        let last = panels.len().checked_sub(1);
        let mut events = Vec::new();
        let mut new = Vec::new();
        for (depth, panel) in panels.into_iter().enumerate() {
            let was = old.iter().find(|(_, p)| p.hwnd == panel.hwnd);
            let id = match was {
                Some((id, p)) if p.alike(&panel) => *id,
                _ => {
                    self.next = self.next.wrapping_add(1);
                    self.next
                }
            };
            match was {
                None if !panel.edits() => events.push(Event::Plain(self.root(Some(id)), UIA_MenuOpenedEventId)),
                Some((before, _)) if *before != id => events.push(Event::Rows(self.root(Some(id)))),
                _ => {}
            }
            // 키보드는 가장 깊은 메뉴에 있습니다: 거기서 옮겨 갔거나, 그 메뉴가 막 가장 깊어졌습니다.
            let moved = was.is_none_or(|(before, p)| *before != id || p.focus != panel.focus) || Some(depth) != old.len().checked_sub(1);
            if Some(depth) == last
                && moved
                && let Some(item) = panel.focused()
            {
                events.push(Event::Plain(self.child(id, item.row), UIA_AutomationFocusChangedEventId));
            }
            if let (Some((_, before)), Some(item)) = (was, panel.items.first())
                && let What::Edit { value, .. } = &item.what
                && before.items.first().is_some_and(|i| i.what != item.what)
            {
                events.push(Event::Value(self.child(id, item.row), value.clone()));
            }
            new.push((id, panel));
        }
        for (_, gone) in old.iter().filter(|(_, p)| !p.edits() && !new.iter().any(|(_, n)| n.hwnd == p.hwnd)) {
            tracing::trace!("menu: closed {}", gone.name);
            events.push(Event::Plain(self.root(None), UIA_MenuClosedEventId));
        }
        self.state.lock().unwrap().panels = new;
        self.events.append(&mut events);
    }

    /// 쌓인 알릴 일.
    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// id인 판이 몇 번째 단계인지.
    pub fn level(&self, id: u32) -> Option<usize> {
        self.state.lock().unwrap().panels.iter().position(|(i, _)| *i == id)
    }

    /// [Act::Write]로 넣을 글.
    pub fn value(&self) -> Option<String> {
        self.state.lock().unwrap().value.take()
    }
}

fn uia_rect(r: Rect) -> UiaRect {
    UiaRect {
        left: r.x.into(),
        top: r.y.into(),
        width: r.w.into(),
        height: r.h.into(),
    }
}

fn none<T>() -> Result<T> {
    Err(Error::empty())
}

// ---- 창: 판 하나, 또는 키보드를 받는 주인 창

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root {
    state: Shared,
    /// None이면 주인 창.
    panel: Option<u32>,
}

impl Root_Impl {
    fn read<T>(&self, f: impl FnOnce(&Panel) -> T) -> Option<T> {
        self.state.lock().unwrap().panel(self.panel?).map(f)
    }

    fn child(&self, panel: u32, row: usize) -> Result<IRawElementProviderFragment> {
        Ok(Child {
            state: self.state.clone(),
            panel,
            row,
        }
        .into())
    }

    fn end(&self, last: bool) -> Result<IRawElementProviderFragment> {
        let row = self
            .read(|p| if last { p.items.last() } else { p.items.first() }.map(|i| i.row))
            .flatten();
        match (self.panel, row) {
            (Some(panel), Some(row)) => self.child(panel, row),
            _ => none(),
        }
    }
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        none()
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let menu = self.read(|p| !p.edits()).unwrap_or(false);
        Ok(match id {
            UIA_NamePropertyId => VARIANT::from(BSTR::from(self.read(|p| p.name.clone()).unwrap_or_default())),
            UIA_ControlTypePropertyId => VARIANT::from(if menu { UIA_MenuControlTypeId.0 } else { UIA_PaneControlTypeId.0 }),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(false),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        let hwnd = self.read(|p| p.hwnd).unwrap_or(self.state.lock().unwrap().host);
        // SAFETY: 우리 창. 이미 닫혔으면 실패할 뿐입니다.
        unsafe { UiaHostProviderFromHwnd(HWND(hwnd as _)) }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        match direction {
            NavigateDirection_FirstChild => self.end(false),
            NavigateDirection_LastChild => self.end(true),
            _ => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        // 창 루트라 호스트의 것.
        Ok(std::ptr::null_mut())
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(uia_rect(self.read(|p| p.rect).unwrap_or_default()))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_interface())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let row = self
            .read(|p| p.items.iter().find(|i| i.rect.has(x as i32, y as i32)).map(|i| i.row))
            .flatten();
        match (self.panel, row) {
            (Some(panel), Some(row)) => self.child(panel, row),
            _ => Ok(self.to_interface()),
        }
    }
    /// 키보드가 있는 줄: 주인 창에 물어도 가장 깊은 메뉴의 줄을 답합니다.
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let found = {
            let state = self.state.lock().unwrap();
            state
                .panels
                .last()
                .filter(|(id, _)| self.panel.is_none_or(|p| p == *id))
                .and_then(|(id, p)| Some((*id, p.focused()?.row)))
        };
        match found {
            Some((panel, row)) => self.child(panel, row),
            None => none(),
        }
    }
}

// ---- 줄이나 입력 상자

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    IExpandCollapseProvider,
    IValueProvider
)]
struct Child {
    state: Shared,
    panel: u32,
    row: usize,
}

impl Child_Impl {
    fn item(&self) -> Result<Item> {
        let state = self.state.lock().unwrap();
        let found = state.panel(self.panel).and_then(|p| p.items.iter().find(|i| i.row == self.row));
        found.cloned().ok_or_else(|| ELEMENT_NOT_AVAILABLE.into())
    }

    /// 형제 가운데 이 줄에서 by만큼 떨어진 것.
    fn sibling(&self, by: isize) -> Result<IRawElementProviderFragment> {
        let row = {
            let state = self.state.lock().unwrap();
            state.panel(self.panel).and_then(|p| {
                let at = p.items.iter().position(|i| i.row == self.row)?;
                Some(p.items.get(at.checked_add_signed(by)?)?.row)
            })
        };
        match row {
            Some(row) => Ok(Child {
                state: self.state.clone(),
                panel: self.panel,
                row,
            }
            .into()),
            None => none(),
        }
    }

    fn root(&self) -> Root {
        Root {
            state: self.state.clone(),
            panel: Some(self.panel),
        }
    }

    fn act(&self, act: Act) -> Result<()> {
        if !self.item()?.enabled {
            return Err(ELEMENT_NOT_ENABLED.into());
        }
        let host = self.state.lock().unwrap().host;
        let lparam = LPARAM((act as isize) << 16 | self.row as isize);
        // SAFETY: 우리 창에 보내는 메시지.
        unsafe { PostMessageW(Some(HWND(host as _)), WM_ACT, WPARAM(self.panel as usize), lparam) }
    }
}

impl IRawElementProviderSimple_Impl for Child_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        match (pattern, self.item()?.what) {
            (UIA_InvokePatternId, What::Item | What::Toggle(_)) => self.to_interface::<IInvokeProvider>().cast(),
            (UIA_TogglePatternId, What::Toggle(_)) => self.to_interface::<IToggleProvider>().cast(),
            (UIA_ExpandCollapsePatternId, What::Sub(_)) => self.to_interface::<IExpandCollapseProvider>().cast(),
            (UIA_ValuePatternId, What::Edit { .. }) => self.to_interface::<IValueProvider>().cast(),
            _ => none(),
        }
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let item = self.item()?;
        let edit = matches!(item.what, What::Edit { .. });
        let focused = || {
            let state = self.state.lock().unwrap();
            state.panels.last().is_some_and(|(id, p)| *id == self.panel && p.focus == Some(self.row))
        };
        Ok(match id {
            UIA_NamePropertyId => VARIANT::from(BSTR::from(item.name)),
            UIA_ControlTypePropertyId => VARIANT::from(if edit { UIA_EditControlTypeId.0 } else { UIA_MenuItemControlTypeId.0 }),
            UIA_HelpTextPropertyId => match item.what {
                What::Edit { hint, .. } => VARIANT::from(BSTR::from(hint)),
                _ => VARIANT::default(),
            },
            UIA_IsEnabledPropertyId | UIA_IsKeyboardFocusablePropertyId => VARIANT::from(item.enabled),
            UIA_HasKeyboardFocusPropertyId => VARIANT::from(focused()),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
}

impl IRawElementProviderFragment_Impl for Child_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        match direction {
            NavigateDirection_Parent => Ok(self.root().into()),
            NavigateDirection_NextSibling => self.sibling(1),
            NavigateDirection_PreviousSibling => self.sibling(-1),
            _ => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        // SAFETY: 새 i32 세 개짜리 배열을 그 자리에서 채웁니다.
        unsafe {
            let ids = SafeArrayCreateVector(VT_I4, 0, 3);
            if ids.is_null() {
                return Err(E_OUTOFMEMORY.into());
            }
            let values = [UiaAppendRuntimeId as i32, self.panel as i32, self.row as i32];
            for (i, v) in values.iter().enumerate() {
                SafeArrayPutElement(ids, &(i as i32), (v as *const i32).cast())?;
            }
            Ok(ids)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(uia_rect(self.item()?.rect))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        self.act(Act::Focus)
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.root().into())
    }
}

impl IInvokeProvider_Impl for Child_Impl {
    fn Invoke(&self) -> Result<()> {
        self.act(Act::Press)
    }
}

impl IToggleProvider_Impl for Child_Impl {
    fn Toggle(&self) -> Result<()> {
        self.act(Act::Press)
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        let on = matches!(self.item()?.what, What::Toggle(true));
        Ok(if on { ToggleState_On } else { ToggleState_Off })
    }
}

impl IExpandCollapseProvider_Impl for Child_Impl {
    fn Expand(&self) -> Result<()> {
        self.act(Act::Press)
    }
    fn Collapse(&self) -> Result<()> {
        self.act(Act::Collapse)
    }
    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> {
        let open = matches!(self.item()?.what, What::Sub(true));
        Ok(if open {
            ExpandCollapseState_Expanded
        } else {
            ExpandCollapseState_Collapsed
        })
    }
}

impl IValueProvider_Impl for Child_Impl {
    fn SetValue(&self, value: &PCWSTR) -> Result<()> {
        // SAFETY: UI Automation이 넘긴 끝이 0인 글.
        let value = unsafe { value.to_string() }.unwrap_or_default();
        self.state.lock().unwrap().value = Some(value);
        self.act(Act::Write)
    }
    fn Value(&self) -> Result<BSTR> {
        match self.item()?.what {
            What::Edit { value, .. } => Ok(BSTR::from(value)),
            _ => Ok(BSTR::new()),
        }
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(BOOL(0))
    }
}
