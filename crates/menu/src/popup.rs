//! 메뉴 판 하나의 창: 아래에서부터 그림자, 아크릴, 그 위의 줄들. 합성기가 겹치고 움직이며, 이
//! 프로세스는 바뀔 때만 다시 그립니다.
use windows::Foundation::TimeSpan;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBrush, CompositionDrawingSurface, CompositionNineGridBrush, CompositionStretch, Compositor, ContainerVisual, RectangleClip,
    SpriteVisual,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, Interface, PCWSTR, Result, h, w};
use windows_numerics::{Vector2, Vector3};

use crate::acrylic;
use crate::gfx::Gfx;
use crate::layout::{Rect, Scale};
use crate::style::{BORDER, INSETS, RADIUS, Shadow, Theme};

/// 메뉴 판의 창 클래스.
pub const CLASS: PCWSTR = w!("WirDrop.Menu");
/// 여는 동작: 메뉴 높이의 몇 배만큼 밀려 있다가 이 시간에 제자리로 옵니다.
const OPEN_TICKS: i64 = 250 * 10_000;
/// 그림자를 만드는 상자의 한 변 (유효 픽셀).
const SHADOW_BOX: f32 = 64.0;
pub const ROOT_SLIDE: f32 = 0.5;
pub const SUB_SLIDE: f32 = 0.67;
/// 한 줄 입력을 여는 동작: 이만큼(유효 픽셀) 위에서 내려오며 나타납니다.
const DROP: f32 = 50.0;
const DROP_TICKS: i64 = 367 * 10_000;
const FADE_TICKS: i64 = 83 * 10_000;

/// 창이 나타나는 모습.
#[derive(Clone, Copy, PartialEq)]
pub enum Entrance {
    /// 바로.
    None,
    /// 메뉴: 판 높이의 배수만큼 (음수면 위에서 아래로) 밀린 곳에서 미끄러져 옵니다.
    Slide(f32),
    /// 한 줄 입력: 위에서 내려오며 짙어집니다.
    Drop,
}

/// 판 뒤에 까는 것.
#[derive(Clone, Copy, PartialEq)]
pub enum Back {
    Acrylic,
    Solid(D2D1_COLOR_F),
}

pub struct Popup {
    pub hwnd: HWND,
    /// 화면에서 판의 자리 (그림자 둘레를 뺀 것, 물리 픽셀).
    pub rect: Rect,
    scale: Scale,
    compositor: Compositor,
    _target: DesktopWindowTarget,
    slide: ContainerVisual,
    shadow: Option<(SpriteVisual, i32)>,
    back: SpriteVisual,
    clip: RectangleClip,
    face: SpriteVisual,
    surface: Option<CompositionDrawingSurface>,
}

impl Drop for Popup {
    fn drop(&mut self) {
        // SAFETY: 이 스레드가 만든 창.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn color(c: D2D1_COLOR_F) -> Color {
    let byte = |v: f32| (v * 255.0).round() as u8;
    Color {
        A: byte(c.a),
        R: byte(c.r),
        G: byte(c.g),
        B: byte(c.b),
    }
}

/// 창이 판보다 넓은 둘레 (왼, 위, 오른, 아래, 물리 픽셀).
fn insets(s: Scale) -> (i32, i32, i32, i32) {
    (s.px_ceil(INSETS.0), s.px_ceil(INSETS.1), s.px_ceil(INSETS.2), s.px_ceil(INSETS.3))
}

impl Popup {
    /// 보이지 않는 창과 그 안의 층들. [Popup::place]와 [Popup::paint] 뒤에 [Popup::show]로 띄웁니다.
    pub fn new(compositor: &Compositor, gfx: &Gfx, theme: &Theme, back: Back, depth: usize, scale: Scale) -> Result<Popup> {
        // SAFETY: 우리 창 클래스의 창과 그 속성들.
        let hwnd = unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?;
            let yes = BOOL(1);
            for attribute in [DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_TRANSITIONS_FORCEDISABLED] {
                let _ = DwmSetWindowAttribute(hwnd, attribute, (&yes as *const BOOL).cast(), size_of::<BOOL>() as u32);
            }
            hwnd
        };
        let made = (|| {
            // SAFETY: 방금 만든 창.
            let target = unsafe { compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, true)? };
            let slide = compositor.CreateContainerVisual()?;
            target.SetRoot(&slide)?;
            let layers = slide.Children()?;
            let shadow = shadow(compositor, gfx, &theme.shadows(depth), scale)?;
            if let Some((visual, _)) = &shadow {
                layers.InsertAtTop(visual)?;
            }
            let brush: CompositionBrush = match back {
                Back::Acrylic => acrylic::brush(compositor, &theme.acrylic)?,
                Back::Solid(c) => compositor.CreateColorBrushWithColor(color(c))?.cast()?,
            };
            let back = compositor.CreateSpriteVisual()?;
            back.SetBrush(&brush)?;
            let clip = compositor.CreateRectangleClip()?;
            back.SetClip(&clip)?;
            layers.InsertAtTop(&back)?;
            let face = compositor.CreateSpriteVisual()?;
            layers.InsertAtTop(&face)?;
            Ok((target, slide, shadow, back, clip, face))
        })();
        let (target, slide, shadow, back, clip, face) = match made {
            Ok(made) => made,
            Err(e) => {
                // SAFETY: 방금 만든 창.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(e);
            }
        };
        Ok(Popup {
            hwnd,
            rect: Rect::default(),
            scale,
            compositor: compositor.clone(),
            _target: target,
            slide,
            shadow,
            back,
            clip,
            face,
            surface: None,
        })
    }

    /// 판을 rect에 둡니다. 크기가 바뀌면 [Popup::paint]로 다시 그려야 합니다.
    pub fn place(&mut self, rect: Rect) -> Result<()> {
        let (l, t, r, b) = insets(self.scale);
        if (rect.w, rect.h) != (self.rect.w, self.rect.h) {
            let size = |w: i32, h: i32| Vector2 { X: w as f32, Y: h as f32 };
            let at = |x: i32, y: i32| Vector3 {
                X: x as f32,
                Y: y as f32,
                Z: 0.0,
            };
            self.slide.SetSize(size(rect.w + l + r, rect.h + t + b))?;
            if let Some((shadow, margin)) = &self.shadow {
                shadow.SetSize(size(rect.w + 2 * margin, rect.h + 2 * margin))?;
                shadow.SetOffset(at(l - margin, t - margin))?;
            }
            for layer in [&self.back, &self.face] {
                layer.SetSize(size(rect.w, rect.h))?;
                layer.SetOffset(at(l, t))?;
            }
            // 아크릴은 테두리 안쪽까지만 깔리고, 반투명한 테두리 뒤로는 화면이 그대로 비칩니다.
            let k = self.scale.0 as f32;
            let inset = BORDER * k;
            self.clip.SetLeft(inset)?;
            self.clip.SetTop(inset)?;
            self.clip.SetRight(rect.w as f32 - inset)?;
            self.clip.SetBottom(rect.h as f32 - inset)?;
            let r = (RADIUS - BORDER / 2.0) * k;
            let radius = Vector2 { X: r, Y: r };
            self.clip.SetTopLeftRadius(radius)?;
            self.clip.SetTopRightRadius(radius)?;
            self.clip.SetBottomLeftRadius(radius)?;
            self.clip.SetBottomRightRadius(radius)?;
            self.surface = None;
        }
        self.rect = rect;
        // SAFETY: 우리 창.
        unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                rect.x - l,
                rect.y - t,
                rect.w + l + r,
                rect.h + t + b,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        }
    }

    /// 크기는 두고 자리만 옮깁니다 (끄는 동안).
    pub fn shift(&mut self, x: i32, y: i32) {
        let (l, t, ..) = insets(self.scale);
        (self.rect.x, self.rect.y) = (x, y);
        // SAFETY: 우리 창.
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, x - l, y - t, 0, 0, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE);
        }
    }

    /// 판에 그릴 표면. 크기가 바뀌었으면 새것입니다.
    pub fn canvas(&mut self, gfx: &Gfx) -> Result<CompositionDrawingSurface> {
        if let Some(surface) = &self.surface {
            return Ok(surface.clone());
        }
        let surface = gfx.surface(self.rect.w, self.rect.h)?;
        let brush = self.compositor.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.0)?;
        brush.SetVerticalAlignmentRatio(0.0)?;
        self.face.SetBrush(&brush)?;
        self.surface = Some(surface.clone());
        Ok(surface)
    }

    /// 창을 띄웁니다.
    pub fn show(&self, entrance: Entrance) -> Result<()> {
        let (from, ticks, curve) = match entrance {
            Entrance::None => (0.0, 0, None),
            Entrance::Slide(ratio) => (self.rect.h as f32 * ratio, OPEN_TICKS, Some([0.0, 0.0, 0.0, 1.0])),
            Entrance::Drop => (-DROP * self.scale.0 as f32, DROP_TICKS, Some([0.1, 0.9, 0.2, 1.0])),
        };
        if let Some([x1, y1, x2, y2]) = curve {
            self.slide.SetOffset(Vector3 { X: 0.0, Y: from, Z: 0.0 })?;
            let ease = self
                .compositor
                .CreateCubicBezierEasingFunction(Vector2 { X: x1, Y: y1 }, Vector2 { X: x2, Y: y2 })?;
            let move_in = self.compositor.CreateScalarKeyFrameAnimation()?;
            move_in.InsertKeyFrame(0.0, from)?;
            move_in.InsertKeyFrameWithEasingFunction(1.0, 0.0, &ease)?;
            move_in.SetDuration(TimeSpan { Duration: ticks })?;
            self.slide.StartAnimation(h!("Offset.Y"), &move_in)?;
        }
        if entrance == Entrance::Drop {
            let fade = self.compositor.CreateScalarKeyFrameAnimation()?;
            fade.InsertKeyFrame(0.0, 0.0)?;
            fade.InsertKeyFrameWithEasingFunction(1.0, 1.0, &self.compositor.CreateLinearEasingFunction()?)?;
            fade.SetDuration(TimeSpan { Duration: FADE_TICKS })?;
            self.slide.StartAnimation(h!("Opacity"), &fade)?;
        }
        // SAFETY: 우리 창.
        unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSIZE | SWP_NOMOVE,
            )
        }
    }
}

/// 어떤 크기의 판에도 쓰는 그림자: 작은 상자의 그림자를 그려 두고 모서리는 그대로, 변만 늘입니다.
/// 돌려주는 수는 그림자가 판 밖으로 나가는 거리. WinUI처럼 상자를 한 칸 줄이고 그만큼 더 번지게 해,
/// 반투명한 테두리 뒤에도 그림자가 깔립니다.
fn shadow(compositor: &Compositor, gfx: &Gfx, shadows: &[Shadow], s: Scale) -> Result<Option<(SpriteVisual, i32)>> {
    if shadows.is_empty() {
        return Ok(None);
    }
    let k = s.0 as f32;
    let shadows: Vec<Shadow> = shadows
        .iter()
        .map(|w| Shadow {
            blur: (w.blur + 1.0) * k,
            y: w.y * k,
            opacity: w.opacity,
        })
        .collect();
    let reach = shadows.iter().fold(0.0f32, |a, w| a.max(w.blur + w.y)).ceil() as i32;
    // 상자의 크기와 늘이지 않는 모서리도 WinUI의 것: 한 줄짜리 메뉴에도 모서리가 겹치지 않습니다.
    let corner = s.px_ceil(RADIUS + 1.0);
    let side = s.px(SHADOW_BOX);
    let size = side + 2 * reach;
    let surface = gfx.surface(size, size)?;
    gfx.draw(&surface, |pen| {
        let inside = D2D_RECT_F {
            left: reach as f32 + k,
            top: reach as f32 + k,
            right: (reach + side) as f32 - k,
            bottom: (reach + side) as f32 - k,
        };
        pen.shadow(inside, RADIUS * k, &shadows, (size, size))
    })?;
    let brush = compositor.CreateSurfaceBrushWithSurface(&surface)?;
    brush.SetStretch(CompositionStretch::Fill)?;
    let grid: CompositionNineGridBrush = compositor.CreateNineGridBrush()?;
    grid.SetSource(&brush)?;
    grid.SetInsets((reach + corner) as f32)?;
    grid.SetIsCenterHollow(true)?;
    let visual = compositor.CreateSpriteVisual()?;
    visual.SetBrush(&grid)?;
    Ok(Some((visual, reach)))
}
