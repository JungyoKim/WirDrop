//! 한 줄 입력: 제목, 입력 상자, 안내 글이 든 판. 치수와 색, 여는 동작은 WinUI의 Flyout과 그 안의
//! TextBox의 것이고, 글자를 다루는 일은 [Edit]가 합니다.
use std::ops::Range;

use windows::UI::Composition::Compositor;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::DirectWrite::{DWRITE_CLUSTER_METRICS, DWRITE_HIT_TEST_METRICS, IDWriteTextLayout};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, GetKeyState, VIRTUAL_KEY, VK_A, VK_BACK, VK_C, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_INSERT,
    VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_UP, VK_V, VK_X, VK_Y, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageTime, GetSystemMetrics, SM_CXDOUBLECLK};
use windows::core::{BOOL, Result};

use crate::access::{Item, Panel, What};
use crate::edit::Edit;
use crate::gfx::{Face, Gfx, extent};
use crate::layout::{Rect, Scale};
use crate::placement::{Screen, centre};
use crate::popup::{Back, Entrance, Popup};
use crate::style::*;
use crate::{OnText, clipboard};

/// 판의 안쪽 여백 (왼, 위, 오른, 아래), 줄 사이, 상자와 제목의 폭 (유효 픽셀). 상자는 긴 글을 따라
/// 판이 WinUI Flyout의 가장 넓은 폭(456)이 될 때까지 넓어지고, 그 뒤로는 글이 안에서 밀립니다.
const PADDING: (f32, f32, f32, f32) = (16.0, 15.0, 16.0, 17.0);
const SPACING: f32 = 8.0;
const WIDTH: f32 = 280.0;
const WIDEST: f32 = 456.0 - PADDING.0 - PADDING.2 - 2.0 * BORDER;
/// 제목을 잡고 옮기는 곳의 높이.
const GRAB: f32 = 42.0;
/// 입력 상자: 가장 작은 높이, 안쪽 여백, 지우기 단추의 바깥 여백.
const BOX_HEIGHT: f32 = 32.0;
const BOX_PADDING: (f32, f32, f32, f32) = (10.0, 5.0, 6.0, 6.0);
const BUTTON_MARGIN: f32 = 4.0;
/// 안내 글의 불투명도.
const HINT: f32 = 0.7;

/// 한 일의 결과로 창이 할 일.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply {
    Nothing,
    /// 다시 그립니다.
    Redraw,
    /// 글이나 커서가 바뀌었습니다: 커서를 다시 켜고 그립니다.
    Changed,
    Close,
    Done,
}

/// 놓인 것들 (판의 왼쪽 위에서부터의 물리 픽셀).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spots {
    size: (i32, i32),
    title: (i32, i32),
    input: Rect,
    /// 글이 보이는 칸: 지우기 단추가 없을 때의 폭.
    view: Rect,
    /// 지우기 단추.
    button: Rect,
    glyph: (i32, i32),
    hint: (i32, i32),
    /// 선택의 높이 (반올림하지 않은 물리 픽셀).
    tall: f32,
}

/// 입력 창에 든 글들의 크기 (유효 픽셀): 제목, 안내 글, 입력한 글, 지우기 단추의 글자.
#[derive(Clone, Copy)]
struct Sizes {
    title: (f32, f32),
    hint: (f32, f32),
    typed: (f32, f32),
    mark: (f32, f32),
}

fn spots(sizes: &Sizes, s: Scale) -> Spots {
    let Sizes { title, hint, typed, mark } = *sizes;
    let line = typed.1;
    let px = |v: f32| s.px(s.round(v));
    let edge = px(BORDER);
    let (x, y) = (edge + px(PADDING.0), edge + px(PADDING.1));
    let gap = px(SPACING);
    let height = (px(2.0 * BORDER) + px(BOX_PADDING.1 + BOX_PADDING.3) + px(line.ceil())).max(px(BOX_HEIGHT));
    let wanted = px(2.0 * BORDER) + px(BOX_PADDING.0 + BOX_PADDING.2) + px(typed.0.round()) + height;
    let width = px(WIDTH).max(s.px(s.ceil(hint.0))).max(wanted.min(px(WIDEST)));
    let input = Rect::new(x, y + s.px(s.ceil(title.1)) + gap, width, height);
    let view = Rect::new(
        input.x + edge + px(BOX_PADDING.0),
        input.y + edge + px(BOX_PADDING.1),
        width - px(2.0 * BORDER) - px(BOX_PADDING.0 + BOX_PADDING.2),
        s.px_ceil(line.ceil()),
    );
    let margin = px(BUTTON_MARGIN);
    // 지우기 단추의 칸은 상자의 높이만큼 넓은 정사각형입니다.
    let button = Rect::new(input.right() - height, input.y + margin, height - margin, height - 2 * margin);
    let middle = |room: i32, size: f32| (room - s.px(s.ceil(size)) + 1) / 2;
    let hint_y = input.bottom() + gap;
    Spots {
        size: (
            width + px(PADDING.0 + PADDING.2) + 2 * edge,
            (hint_y + s.px(s.ceil(hint.1)) + px(PADDING.1 + PADDING.3) - px(PADDING.1) + edge).max(px(40.0)),
        ),
        title: (x, y),
        input,
        view,
        button,
        glyph: (button.x + middle(button.w, mark.0), button.y + middle(button.h, mark.1)),
        hint: (x, hint_y),
        tall: line.ceil() * s.0 as f32,
    }
}

/// 마지막으로 누른 때와 곳, 잇달아 누른 횟수: 두 번이면 낱말, 세 번이면 모두 선택합니다.
#[derive(Clone, Copy, Default)]
struct Clicks {
    time: i32,
    x: i32,
    count: u32,
}

pub struct Field {
    pub popup: Popup,
    pub edit: Edit,
    pub title: String,
    hint: String,
    on_done: Option<OnText>,
    theme: Theme,
    input: InputLook,
    scale: Scale,
    /// 글이 길어져 판이 넓어질 때 넘지 않을 곳.
    work: Rect,
    sizes: Sizes,
    spots: Spots,
    /// 상자가 좁아 왼쪽으로 밀려 나간 거리 (물리 픽셀).
    scroll: i32,
    /// 커서가 켜져 있습니다 (깜빡임).
    pub lit: bool,
    over_button: bool,
    button_down: bool,
    selecting: bool,
    clicks: Clicks,
    /// 아크릴처럼 보이는 무늬를 깝니다.
    grain: bool,
}

fn held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: 평범한 조회.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

fn faded(c: D2D1_COLOR_F, by: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { a: c.a * by, ..c }
}

/// 무엇을 묻는지.
pub struct Question {
    pub title: String,
    pub initial: String,
    pub hint: String,
    pub on_done: OnText,
}

impl Field {
    /// x, y를 가운데로 하는 입력. 아직 보이지 않습니다. grain이면 WinUI의 앱 안 아크릴처럼 무늬를
    /// 깝니다 (투명 효과를 끄면 단색입니다).
    pub fn new(compositor: &Compositor, gfx: &Gfx, (x, y): (i32, i32), screen: &Screen, theme: Theme, grain: bool, ask: Question) -> Result<Field> {
        let s = screen.scale;
        let sizes = Sizes {
            title: extent(&gfx.text_layout(Face::Plain, &ask.title, Some(WIDTH))?),
            hint: gfx.measure(Face::Hint, &ask.hint),
            typed: gfx.measure(Face::Plain, &ask.initial),
            mark: gfx.measure(Face::Mark, &CLEAR_GLYPH.to_string()),
        };
        let spots = spots(&sizes, s);
        let back = Back::Solid(if grain { theme.acrylic.tint } else { theme.fallback });
        let mut popup = Popup::new(compositor, gfx, &theme, back, 0, s)?;
        popup.place(centre(x, y, spots.size, 0, screen.work).place(spots.size, screen))?;
        Ok(Field {
            popup,
            edit: Edit::new(&ask.initial),
            title: ask.title,
            hint: ask.hint,
            on_done: Some(ask.on_done),
            input: InputLook::now(&theme),
            theme,
            scale: s,
            work: screen.work,
            sizes,
            spots,
            scroll: 0,
            lit: true,
            over_button: false,
            button_down: false,
            selecting: false,
            clicks: Clicks::default(),
            grain,
        })
    }

    pub fn show(&self, animated: bool) -> Result<()> {
        self.popup.show(if animated { Entrance::Drop } else { Entrance::None })
    }

    /// Enter를 눌렀습니다: 입력한 것을 넘길 곳.
    pub fn answer(&mut self) -> Option<(OnText, String)> {
        Some((self.on_done.take()?, self.edit.text()))
    }

    /// 글이 길어지고 짧아지는 대로 상자를 맞춥니다: 왼쪽 위는 그대로, 화면을 넘으면 왼쪽으로.
    pub fn fit(&mut self, gfx: &Gfx) -> Result<()> {
        self.sizes.typed.0 = extent(&self.shaped(gfx)?).0;
        let spots = spots(&self.sizes, self.scale);
        if spots == self.spots {
            return Ok(());
        }
        self.spots = spots;
        let (at, (w, h)) = (self.popup.rect, spots.size);
        let x = at.x.min((self.work.right() - w).max(self.work.x));
        self.popup.place(Rect::new(if w > at.w { x } else { at.x }, at.y, w, h))
    }

    /// 화면 읽기 프로그램에 보일 것: 제목이 이름이고 안내 글이 도움말인 입력 상자.
    pub fn told(&self) -> Panel {
        Panel {
            hwnd: self.popup.hwnd.0 as isize,
            name: self.title.clone(),
            rect: self.popup.rect,
            items: vec![Item {
                row: 0,
                name: self.title.clone(),
                what: What::Edit {
                    value: self.edit.text(),
                    hint: self.hint.clone(),
                },
                enabled: true,
                rect: self.input_on_screen(),
            }],
            focus: Some(0),
        }
    }

    // ---- 글의 자리

    fn shaped(&self, gfx: &Gfx) -> Result<IDWriteTextLayout> {
        gfx.text_layout(Face::Plain, &self.edit.text(), None)
    }

    /// 글의 at번째 자리의 가로 위치 (글의 처음에서부터의 유효 픽셀).
    fn x_of(shaped: &IDWriteTextLayout, at: usize) -> f32 {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: 지역 변수에 대한 출력 포인터.
        let _ = unsafe { shaped.HitTestTextPosition(at as u32, false, &mut x, &mut y, &mut m) };
        x
    }

    /// 커서의 가로 위치 (물리 픽셀). WinUI의 입력 상자는 커서와 선택을 유효 픽셀 하나하나에 맞춥니다.
    fn caret_x(&self, shaped: &IDWriteTextLayout, at: usize) -> i32 {
        self.scale.px(Self::x_of(shaped, at).round())
    }

    /// 글자의 경계들.
    fn stops(&self, gfx: &Gfx) -> Vec<usize> {
        let mut clusters = vec![DWRITE_CLUSTER_METRICS::default(); self.edit.text().encode_utf16().count() + 1];
        let mut count = 0;
        if let Ok(shaped) = self.shaped(gfx) {
            // SAFETY: 글자 수보다 많은 묶음은 없습니다.
            let _ = unsafe { shaped.GetClusterMetrics(Some(&mut clusters), &mut count) };
        }
        let mut at = 0;
        let mut all = vec![0];
        for c in &clusters[..count as usize] {
            at += usize::from(c.length);
            all.push(at);
        }
        all
    }

    fn clearable(&self) -> bool {
        !self.edit.is_empty()
    }

    /// 글이 보이는 칸 (판에서의 자리).
    fn view(&self) -> Rect {
        let mut view = self.spots.view;
        if self.clearable() {
            view.w -= self.spots.input.h;
        }
        view
    }

    /// 커서의 화면 자리: 입력기가 후보 창을 여는 곳.
    pub fn caret_on_screen(&self, gfx: &Gfx) -> Rect {
        let view = self.view();
        let x = self.shaped(gfx).map(|l| self.caret_x(&l, self.edit.caret())).unwrap_or(0) - self.scroll;
        Rect::new(self.popup.rect.x + view.x + x.clamp(0, view.w), self.popup.rect.y + view.y, 1, view.h)
    }

    /// 입력 상자의 화면 자리.
    pub fn input_on_screen(&self) -> Rect {
        self.spots.input.moved(self.popup.rect.x, self.popup.rect.y)
    }

    // ---- 그리기

    pub fn paint(&mut self, gfx: &Gfx) -> Result<()> {
        let s = self.scale;
        let k = s.0 as f32;
        let surface = self.popup.canvas(gfx)?;
        let shaped = self.shaped(gfx)?;
        let view = self.view();
        let thick = s.px(s.round(1.0));
        let caret = self.caret_x(&shaped, self.edit.caret());
        let end = self.caret_x(&shaped, self.edit.text().encode_utf16().count());
        // 커서가 보이도록 밀고, 지우면 빈자리 없이 되돌립니다. 끝에 선 커서는 칸 바로 밖의 여백에 섭니다.
        self.scroll = self.scroll.min(caret).max(caret - view.w).min((end - view.w).max(0)).max(0);
        let shown = Rect { w: view.w + thick, ..view };
        let left = view.x - self.scroll;
        let span = |r: Range<usize>| {
            let edge = |x: f32| (x * k - 0.5).ceil() as i32;
            let (from, to) = (edge(Self::x_of(&shaped, r.start).floor()), edge(Self::x_of(&shaped, r.end).ceil()));
            Rect::new(left + from, view.y, to - from, view.h)
        };
        let title = gfx.text_layout(Face::Plain, &self.title, Some(WIDTH))?;
        let (theme, look, spots) = (&self.theme, &self.input, &self.spots);
        let (selection, composing) = (self.edit.selection(), self.edit.composing());
        gfx.draw(&surface, |pen| {
            let panel = Rect::new(0, 0, spots.size.0, spots.size.1);
            if self.grain {
                pen.grain(panel, BORDER * k, (RADIUS - BORDER / 2.0) * k, k)?;
            }
            pen.text(&title, spots.title, s, theme.text);
            pen.input_box(spots.input, s, look)?;
            pen.clip(shown, || {
                let at = (left, view.y);
                pen.text_down(&shaped, at, 0.0, s, theme.text);
                if !selection.is_empty() {
                    let marked = span(selection.clone());
                    pen.fill_f(marked, spots.tall, look.selection);
                    pen.clip(marked, || {
                        pen.text_down(&shaped, at, 0.0, s, look.selected_text);
                        Ok(())
                    })?;
                } else if self.lit {
                    pen.fill(Rect::new(left + caret, view.y, thick, view.h), look.caret);
                }
                if let Some(range) = composing.filter(|r| !r.is_empty()) {
                    let under = span(range);
                    pen.fill(Rect::new(under.x, under.bottom() - 2 * thick, under.w, thick), theme.text);
                }
                Ok(())
            })?;
            if self.clearable() {
                let (fill, ink) = match (self.button_down, self.over_button) {
                    (true, true) => (Some(theme.pressed), theme.pressed_chevron),
                    (_, true) => (Some(theme.hover), theme.hot_chevron),
                    _ => (None, theme.chevron),
                };
                if let Some(fill) = fill {
                    pen.fill_rounded(spots.button, ROW_RADIUS * k, fill);
                }
                pen.line(Face::Mark, &CLEAR_GLYPH.to_string(), spots.glyph, s, ink)?;
            }
            let hint = if theme.contrast { theme.text } else { faded(theme.text, HINT) };
            pen.line(Face::Hint, &self.hint, spots.hint, s, hint)?;
            pen.frame(panel, 0.0, s.px(s.round(BORDER)) as f32, RADIUS * k, theme.border);
            Ok(())
        })
    }

    // ---- 글쇠

    pub fn key(&mut self, key: VIRTUAL_KEY, gfx: &Gfx, host: HWND) -> Reply {
        let (ctrl, shift) = (held(VK_CONTROL) && !held(VK_MENU), held(VK_SHIFT));
        match key {
            VK_ESCAPE => return Reply::Close,
            VK_RETURN => return Reply::Done,
            VK_LEFT | VK_RIGHT => self.edit.step(key == VK_LEFT, ctrl, shift, &self.stops(gfx)),
            VK_HOME | VK_UP => self.edit.home(shift),
            VK_END | VK_DOWN => self.edit.end(shift),
            VK_BACK => self.edit.erase(true, ctrl, &self.stops(gfx)),
            VK_DELETE if shift => self.cut(host),
            VK_DELETE => self.edit.erase(false, ctrl, &self.stops(gfx)),
            VK_INSERT if ctrl => self.copy(host),
            VK_INSERT if shift => self.paste(host),
            VK_A if ctrl => self.edit.select_all(),
            VK_C if ctrl => self.copy(host),
            VK_X if ctrl => self.cut(host),
            VK_V if ctrl => self.paste(host),
            VK_Z if ctrl && shift => self.edit.redo(),
            VK_Z if ctrl => self.edit.undo(),
            VK_Y if ctrl => self.edit.redo(),
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    /// 글자 하나 (UTF-16 단위). 글쇠 조합이 내는 제어 문자는 버립니다.
    pub fn typed(&mut self, unit: u16) -> Reply {
        if unit < 0x20 || unit == 0x7f {
            return Reply::Nothing;
        }
        self.edit.typed(unit);
        Reply::Changed
    }

    fn copy(&self, host: HWND) {
        let selected = self.edit.selected();
        if !selected.is_empty() {
            clipboard::put(host, &selected);
        }
    }

    fn cut(&mut self, host: HWND) {
        if !self.edit.selection().is_empty() {
            self.copy(host);
            self.edit.erase(true, false, &[]);
        }
    }

    fn paste(&mut self, host: HWND) {
        if let Some(text) = clipboard::get(host) {
            self.edit.paste(&text);
        }
    }

    // ---- 마우스 (화면의 자리)

    fn inside(&self, p: POINT) -> (i32, i32) {
        (p.x - self.popup.rect.x, p.y - self.popup.rect.y)
    }

    fn on_button(&self, p: POINT) -> bool {
        let (x, y) = self.inside(p);
        self.clearable() && self.spots.button.has(x, y)
    }

    /// 글을 고르는 곳 위인지: 그곳에서는 마우스가 I 모양입니다.
    pub fn over_text(&self, p: POINT) -> bool {
        let (x, y) = self.inside(p);
        self.spots.input.has(x, y) && !self.on_button(p)
    }

    /// 제목을 잡고 옮기는 곳인지.
    pub fn grabbed(&self, p: POINT) -> bool {
        self.popup.rect.has(p.x, p.y) && self.inside(p).1 < self.scale.px(GRAB)
    }

    /// 점 아래에 있는 글의 자리: 글자의 가까운 쪽.
    fn text_at(&self, p: POINT, gfx: &Gfx) -> usize {
        let x = self.inside(p).0 - self.view().x + self.scroll;
        let (mut trailing, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        let hit = self.shaped(gfx).and_then(|l| {
            // SAFETY: 지역 변수에 대한 출력 포인터.
            unsafe { l.HitTestPoint((f64::from(x) / self.scale.0) as f32, 1.0, &mut trailing, &mut inside, &mut m) }
        });
        match hit {
            Ok(()) => (m.textPosition + if trailing.as_bool() { m.length } else { 0 }) as usize,
            Err(_) => 0,
        }
    }

    pub fn press(&mut self, p: POINT, gfx: &Gfx) -> Reply {
        if self.on_button(p) {
            self.button_down = true;
            return Reply::Redraw;
        }
        if !self.over_text(p) {
            return Reply::Nothing;
        }
        // SAFETY: 평범한 조회.
        let (time, wait, near) = unsafe { (GetMessageTime(), GetDoubleClickTime(), GetSystemMetrics(SM_CXDOUBLECLK)) };
        let again = time.wrapping_sub(self.clicks.time) as u32 <= wait && (p.x - self.clicks.x).abs() <= near;
        let count = if again { self.clicks.count % 3 + 1 } else { 1 };
        self.clicks = Clicks { time, x: p.x, count };
        let at = self.text_at(p, gfx);
        match count {
            1 => {
                self.edit.place(at, held(VK_SHIFT));
                self.selecting = true;
            }
            2 => self.edit.select_word(at),
            _ => self.edit.select_all(),
        }
        Reply::Changed
    }

    pub fn moved(&mut self, p: POINT, gfx: &Gfx) -> Reply {
        if self.selecting {
            let at = self.text_at(p, gfx);
            if at == self.edit.caret() {
                return Reply::Nothing;
            }
            self.edit.place(at, true);
            return Reply::Changed;
        }
        let over = self.on_button(p);
        if over == self.over_button {
            return Reply::Nothing;
        }
        self.over_button = over;
        Reply::Redraw
    }

    /// 마우스가 판을 떠났습니다.
    pub fn left(&mut self) -> Reply {
        if std::mem::take(&mut self.over_button) {
            Reply::Redraw
        } else {
            Reply::Nothing
        }
    }

    pub fn release(&mut self, p: POINT) -> Reply {
        self.selecting = false;
        if std::mem::take(&mut self.button_down) {
            if self.on_button(p) {
                self.edit.clear();
                self.over_button = false;
                return Reply::Changed;
            }
            return Reply::Redraw;
        }
        Reply::Nothing
    }

    /// 다른 창이 마우스를 가져갔습니다.
    pub fn lost_mouse(&mut self) {
        self.selecting = false;
        self.button_down = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: Sizes = Sizes {
        title: (139.0, 18.62),
        hint: (138.0, 15.96),
        typed: (47.0, 18.62),
        mark: (12.0, 12.0),
    };

    /// WinUI의 입력 창을 찍어 잰 픽셀과 같은 자리.
    #[test]
    fn the_box_sits_where_winui_puts_it() {
        let a = spots(&SIZES, Scale(1.25));
        assert_eq!(a.size, (392, 147));
        assert_eq!(a.input, Rect::new(21, 54, 350, 41));
        assert_eq!((a.view.x, a.view.y, a.view.h), (35, 61, 24));
        assert_eq!(a.button, Rect::new(330, 59, 36, 31));
        assert_eq!(a.hint, (21, 105));
        let b = spots(&SIZES, Scale(1.5));
        assert_eq!(b.size, (472, 177));
        assert_eq!(b.input, Rect::new(26, 65, 420, 49));
        assert_eq!((b.view.x, b.view.y, b.view.h), (43, 75, 29));
        assert_eq!(b.button, Rect::new(397, 71, 43, 37));
    }

    /// w(10.31 유효 픽셀)를 스물두 자부터 서른 자까지 친 WinUI의 입력 상자를 찍어 잰 폭 (125 %).
    #[test]
    fn a_long_name_widens_the_box_like_winui() {
        let width = |typed: f32| {
            spots(
                &Sizes {
                    typed: (typed, 18.62),
                    ..SIZES
                },
                Scale(1.25),
            )
            .input
            .w
        };
        let measured = [350, 360, 373, 387, 399, 412, 425, 438, 450];
        for (n, want) in (22..).zip(measured) {
            assert_eq!(width(n as f32 * 10.31), want, "{n}");
        }
        // 판이 456보다 넓어지지는 않습니다.
        assert_eq!(width(2000.0), 528);
    }

    #[test]
    fn a_long_hint_widens_the_box() {
        let a = spots(
            &Sizes {
                hint: (300.0, 15.96),
                ..SIZES
            },
            Scale(1.0),
        );
        assert_eq!((a.size.0, a.input.w), (334, 300));
    }
}
