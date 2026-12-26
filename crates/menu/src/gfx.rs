//! Direct2D와 DirectWrite: 메뉴의 줄, 글, 아이콘, 그림자를 합성 표면에 그립니다. 좌표는 모두 물리
//! 픽셀이고, 글만 유효 픽셀로 재고 배율을 곱해 그립니다 (WinUI가 하는 대로).
use std::cell::RefCell;
use std::collections::HashMap;

use windows::Foundation::Size;
use windows::Globalization::Fonts::LanguageFontGroup;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::{CompositionDrawingSurface, CompositionGraphicsDevice, Compositor};
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, E_FAIL, HMODULE, POINT};
use windows::Win32::Globalization::GetUserPreferredUILanguages;
use windows::Win32::Globalization::MUI_LANGUAGE_NAME;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_FILL_MODE_ALTERNATE, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES1,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_EXTEND_MODE_WRAP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_PROPERTY_TYPE_FLOAT,
    D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, D3D11_SDK_VERSION, D3D11CreateDevice,
    ID3D11Device,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    IDWriteTextFormat, IDWriteTextLayout, IDWriteTextLayout1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, IDXGIDevice};
use windows::Win32::System::WinRT::Composition::{ICompositionDrawingSurfaceInterop, ICompositorInterop};
use windows::core::{BOOL, Error, HSTRING, Interface, PWSTR, Result};
use windows_numerics::{Matrix3x2, Vector2};

use crate::layout::{Rect, Scale};
use crate::style::{BORDER, InputLook, ROW_RADIUS, Shadow};

/// GPU와 함께 잃었습니다 (드라이버 업데이트, 절전): 장치를 다시 만들고 다시 그립니다.
pub fn device_lost(e: &Error) -> bool {
    let c = e.code();
    c == DXGI_ERROR_DEVICE_REMOVED || c == DXGI_ERROR_DEVICE_RESET || c == D2DERR_RECREATE_TARGET
}

fn d3d(kind: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut device = None;
    // SAFETY: 지역 변수에 대한 출력 포인터.
    unsafe {
        D3D11CreateDevice(
            None,
            kind,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
    }
    device.ok_or_else(|| Error::from(E_FAIL))
}

/// 글꼴과 크기: 메뉴의 글과 아이콘은 이것뿐입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// 메뉴의 줄: Windows의 화면 글꼴, 14. WinUI는 여기서만 글자쌍의 간격을 좁힙니다(커닝).
    Text,
    /// 입력 창의 제목과 입력한 글: 같은 글꼴, 14.
    Plain,
    /// 입력칸 안내 글, 12.
    Hint,
    /// 줄의 아이콘, 16.
    Icon,
    /// 하위 메뉴 꺾쇠와 지우기 단추, 12.
    Mark,
}

pub struct Gfx {
    graphics: CompositionGraphicsDevice,
    dwrite: IDWriteFactory,
    formats: HashMap<Face, IDWriteTextFormat>,
    /// 잰 글의 크기 (유효 픽셀). 메뉴를 다시 놓을 때마다 같은 글을 잽니다.
    sizes: RefCell<HashMap<(Face, String), (f32, f32)>>,
}

impl Gfx {
    pub fn new(compositor: &Compositor) -> Result<Gfx> {
        // SAFETY: 이 스레드에서만 쓰는 공장과 장치.
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            // 메뉴는 바뀔 때만 작은 그림을 그리고 움직임은 합성기가 하므로 CPU로 그립니다 (WARP): GPU
            // 드라이버를 올리면 메모리를 31 MB 더 쥡니다 (12 MB와 43 MB).
            let device = d3d(D3D_DRIVER_TYPE_WARP).or_else(|_| d3d(D3D_DRIVER_TYPE_HARDWARE))?;
            let device: ID2D1Device = factory.CreateDevice(&device.cast::<IDXGIDevice>()?)?;
            let graphics = compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&device)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let locale = ui_language();
            let mut collection = None;
            dwrite.GetSystemFontCollection(&mut collection, false)?;
            let fonts = collection.ok_or_else(|| Error::from(E_FAIL))?;
            let text = text_font(&locale, &fonts);
            // Windows 10에는 Segoe Fluent Icons가 없고, 같은 글자가 든 옛 글꼴이 있습니다.
            let icons = if has(&fonts, "Segoe Fluent Icons") {
                "Segoe Fluent Icons"
            } else {
                "Segoe MDL2 Assets"
            };
            let mut formats = HashMap::new();
            for (face, family, size) in [
                (Face::Text, text.as_str(), 14.0),
                (Face::Plain, text.as_str(), 14.0),
                (Face::Hint, text.as_str(), 12.0),
                (Face::Icon, icons, 16.0),
                (Face::Mark, icons, 12.0),
            ] {
                let format = dwrite.CreateTextFormat(
                    &HSTRING::from(family),
                    &fonts,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    &HSTRING::from(locale.as_str()),
                )?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                formats.insert(face, format);
            }
            Ok(Gfx {
                graphics,
                dwrite,
                formats,
                sizes: RefCell::default(),
            })
        }
    }

    /// 글 한 덩이 (유효 픽셀). width를 주면 그 폭에서 줄을 바꿉니다.
    pub fn text_layout(&self, face: Face, text: &str, width: Option<f32>) -> Result<IDWriteTextLayout> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: 글과 형식은 호출 동안 살아 있습니다.
        unsafe {
            let layout = self
                .dwrite
                .CreateTextLayout(&wide, &self.formats[&face], width.unwrap_or(100_000.0), 100_000.0)?;
            if width.is_some() {
                layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            }
            if face == Face::Text {
                let all = DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: wide.len() as u32,
                };
                layout.cast::<IDWriteTextLayout1>()?.SetPairKerning(true, all)?;
            }
            Ok(layout)
        }
    }

    /// 한 줄 글의 폭과 높이 (유효 픽셀).
    pub fn measure(&self, face: Face, text: &str) -> (f32, f32) {
        let key = (face, text.to_string());
        if let Some(size) = self.sizes.borrow().get(&key) {
            return *size;
        }
        let size = self.text_layout(face, text, None).map(|l| extent(&l)).unwrap_or((0.0, 18.0));
        self.sizes.borrow_mut().insert(key, size);
        size
    }

    pub fn surface(&self, w: i32, h: i32) -> Result<CompositionDrawingSurface> {
        self.graphics.CreateDrawingSurface(
            Size {
                Width: w.max(1) as f32,
                Height: h.max(1) as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
    }

    /// 표면을 비우고 paint로 다시 그립니다.
    pub fn draw(&self, surface: &CompositionDrawingSurface, paint: impl FnOnce(&Pen) -> Result<()>) -> Result<()> {
        let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut offset = POINT::default();
        // SAFETY: BeginDraw와 EndDraw는 늘 짝을 이룹니다.
        unsafe {
            let dc: ID2D1DeviceContext = interop.BeginDraw(None, &mut offset)?;
            dc.SetDpi(96.0, 96.0);
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let painted = dc.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None).and_then(|brush| {
                let pen = Pen {
                    dc: dc.clone(),
                    brush,
                    origin: (offset.x as f32, offset.y as f32),
                    gfx: self,
                };
                pen.reset();
                dc.Clear(Some(&D2D1_COLOR_F::default()));
                paint(&pen)
            });
            let ended = interop.EndDraw();
            painted.and(ended)
        }
    }
}

/// 글이 차지하는 폭과 높이.
pub fn extent(layout: &IDWriteTextLayout) -> (f32, f32) {
    let mut m = DWRITE_TEXT_METRICS::default();
    // SAFETY: m은 지역 변수.
    let _ = unsafe { layout.GetMetrics(&mut m) };
    (m.width, m.height)
}

/// 표면 하나에 그리는 동안의 붓. 좌표는 표면의 왼쪽 위에서부터의 물리 픽셀.
pub struct Pen<'a> {
    pub dc: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    origin: (f32, f32),
    gfx: &'a Gfx,
}

fn rect_f(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x as f32,
        top: r.y as f32,
        right: r.right() as f32,
        bottom: r.bottom() as f32,
    }
}

fn rounded(r: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: r,
        radiusX: radius,
        radiusY: radius,
    }
}

impl Pen<'_> {
    /// 표면이 든 아틀라스 안의 자리로 좌표를 옮깁니다.
    fn reset(&self) {
        // SAFETY: 살아 있는 그리기 문맥.
        unsafe { self.dc.SetTransform(&Matrix3x2::translation(self.origin.0, self.origin.1)) };
    }

    fn color(&self, color: D2D1_COLOR_F) -> &ID2D1SolidColorBrush {
        // SAFETY: 이 문맥의 붓.
        unsafe { self.brush.SetColor(&color) };
        &self.brush
    }

    pub fn fill(&self, r: Rect, color: D2D1_COLOR_F) {
        // SAFETY: 살아 있는 그리기 문맥. 아래 호출들도 같습니다.
        unsafe { self.dc.FillRectangle(&rect_f(r), self.color(color)) };
    }

    /// r 밖으로 나가지 않게 그립니다.
    pub fn clip(&self, r: Rect, paint: impl FnOnce() -> Result<()>) -> Result<()> {
        unsafe { self.dc.PushAxisAlignedClip(&rect_f(r), D2D1_ANTIALIAS_MODE_ALIASED) };
        let painted = paint();
        unsafe { self.dc.PopAxisAlignedClip() };
        painted
    }

    pub fn fill_rounded(&self, r: Rect, radius: f32, color: D2D1_COLOR_F) {
        unsafe { self.dc.FillRoundedRectangle(&rounded(rect_f(r), radius), self.color(color)) };
    }

    /// r의 안쪽으로 from에서 to까지(물리 픽셀, 반올림하지 않음)의 테두리. radius는 r의 모서리.
    pub fn frame(&self, r: Rect, from: f32, to: f32, radius: f32, color: D2D1_COLOR_F) {
        let mut line = rect_f(r);
        let (middle, thick) = ((from + to) / 2.0, to - from);
        line.left += middle;
        line.top += middle;
        line.right -= middle;
        line.bottom -= middle;
        let line = rounded(line, (radius - middle).max(0.0));
        unsafe { self.dc.DrawRoundedRectangle(&line, self.color(color), thick, None) };
    }

    /// r의 왼쪽 위에서 폭 r.w, 높이 height(반올림하지 않음)만큼 칠합니다.
    pub fn fill_f(&self, r: Rect, height: f32, color: D2D1_COLOR_F) {
        let mut area = rect_f(r);
        area.bottom = area.top + height;
        unsafe { self.dc.FillRectangle(&area, self.color(color)) };
    }

    /// 앱 안 아크릴의 무늬: r에서 inset만큼 들어간 둥근 자리에 옅은 점들.
    pub fn grain(&self, r: Rect, inset: f32, radius: f32, k: f32) -> Result<()> {
        let mut area = rect_f(r);
        area.left += inset;
        area.top += inset;
        area.right -= inset;
        area.bottom -= inset;
        let dots = grain_dots();
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let size = D2D_SIZE_U {
            width: GRAIN as u32,
            height: GRAIN as u32,
        };
        // SAFETY: dots는 한 변이 GRAIN인 네 바이트 픽셀들입니다.
        unsafe {
            let tile = self.dc.CreateBitmap(size, Some(dots.as_ptr().cast()), 4 * GRAIN as u32, &properties)?;
            let brush = self.dc.CreateBitmapBrush(
                &tile,
                Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 {
                    extendModeX: D2D1_EXTEND_MODE_WRAP,
                    extendModeY: D2D1_EXTEND_MODE_WRAP,
                    interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                }),
                Some(&D2D1_BRUSH_PROPERTIES {
                    opacity: 0.02,
                    transform: Matrix3x2::scale(k, k),
                }),
            )?;
            self.dc.FillRoundedRectangle(&rounded(area, radius), &brush);
        }
        Ok(())
    }

    /// 키보드가 들어 있는 입력 상자: 옅은 테두리, 아래에는 더 굵은 강조선. 강조선은 바닥에서
    /// foot만큼이고, 배율 때문에 픽셀에 걸치면 그 줄은 테두리 색과 반씩 섞입니다.
    pub fn input_box(&self, r: Rect, s: Scale, look: &InputLook) -> Result<()> {
        let k = s.0 as f32;
        let (edge, foot) = (s.px(s.round(BORDER)) as f32, s.px(s.round(look.foot)) as f32);
        let outer = rect_f(r);
        let inner = D2D_RECT_F {
            left: outer.left + edge,
            top: outer.top + edge,
            right: outer.right - edge,
            bottom: outer.bottom - foot,
        };
        // 모서리는 선의 가운데가 지나는 곳이 반지름입니다: 바깥은 굵기의 반만큼 크고 안쪽은 작습니다.
        let bend = |r: D2D_RECT_F, side: f32, thick: f32| D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: (ROW_RADIUS + side * BORDER / 2.0) * k,
            radiusY: (ROW_RADIUS + side * thick / 2.0) * k,
        };
        let middle = (outer.top + outer.bottom) / 2.0;
        let line = outer.bottom - look.foot * k;
        // SAFETY: 살아 있는 그리기 문맥과 그 공장. 넣은 자르기는 바로 뺍니다.
        unsafe {
            let factory = self.dc.GetFactory()?;
            for (top, bottom, thick, color) in [
                (outer.top, middle, BORDER, look.stroke),
                (middle, line, look.foot, look.stroke),
                (line, outer.bottom, look.foot, look.accent),
            ] {
                let whole = factory.CreateRoundedRectangleGeometry(&bend(outer, 1.0, thick))?;
                let hole = factory.CreateRoundedRectangleGeometry(&bend(inner, -1.0, thick))?;
                let ring = factory.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &[Some(whole.cast()?), Some(hole.cast()?)])?;
                let band = D2D_RECT_F { top, bottom, ..outer };
                self.dc.PushAxisAlignedClip(&band, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                if bottom <= line {
                    self.dc.FillGeometry(&hole, self.color(look.fill), None);
                }
                self.dc.FillGeometry(&ring, self.color(color), None);
                self.dc.PopAxisAlignedClip();
            }
        }
        Ok(())
    }

    /// 글을 왼쪽 위가 at에 오도록 배율 s로 그립니다. WinUI처럼 높이를 픽셀 위로 올린 만큼 내려
    /// 놓습니다 (기준선은 Direct2D가 가까운 픽셀에 맞춥니다).
    pub fn text(&self, layout: &IDWriteTextLayout, at: (i32, i32), s: Scale, color: D2D1_COLOR_F) {
        let height = extent(layout).1;
        self.text_down(layout, at, (s.ceil(height) - height) * s.0 as f32, s, color);
    }

    /// 글을 at에서 down픽셀 아래에 그립니다.
    pub fn text_down(&self, layout: &IDWriteTextLayout, at: (i32, i32), down: f32, s: Scale, color: D2D1_COLOR_F) {
        let k = s.0 as f32;
        unsafe {
            self.dc.SetTransform(&Matrix3x2 {
                M11: k,
                M12: 0.0,
                M21: 0.0,
                M22: k,
                M31: self.origin.0 + at.0 as f32,
                M32: self.origin.1 + at.1 as f32 + down,
            });
            self.dc
                .DrawTextLayout(Vector2::default(), layout, self.color(color), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
        self.reset();
    }

    /// 한 줄 글을 그립니다.
    pub fn line(&self, face: Face, text: &str, at: (i32, i32), s: Scale, color: D2D1_COLOR_F) -> Result<()> {
        self.text(&self.gfx.text_layout(face, text, None)?, at, s, color);
        Ok(())
    }

    /// 둥근 상자 r(모서리 radius)의 그림자들. 거리는 모두 물리 픽셀, size는 표면의 크기.
    pub fn shadow(&self, r: D2D_RECT_F, radius: f32, shadows: &[Shadow], size: (i32, i32)) -> Result<()> {
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let size = D2D_SIZE_U {
            width: size.0 as u32,
            height: size.1 as u32,
        };
        unsafe {
            let side = self.dc.GetDevice()?.CreateDeviceContext(Default::default())?;
            for shadow in shadows {
                let box_: ID2D1Bitmap1 = side.CreateBitmap(size, None, 0, &properties)?;
                side.SetTarget(&box_);
                side.BeginDraw();
                side.Clear(Some(&D2D1_COLOR_F::default()));
                let ink = side.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        a: shadow.opacity,
                        ..Default::default()
                    },
                    None,
                )?;
                side.FillRoundedRectangle(&rounded(r, radius), &ink);
                side.EndDraw(None, None)?;
                side.SetTarget(None);
                let blur = self.dc.CreateEffect(&CLSID_D2D1GaussianBlur)?;
                blur.SetInput(0, &box_, true);
                blur.SetValue(
                    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                    D2D1_PROPERTY_TYPE_FLOAT,
                    &(shadow.blur / 3.0).to_ne_bytes(),
                )?;
                self.dc.DrawImage(
                    &blur.GetOutput()?,
                    Some(&Vector2 { X: 0.0, Y: shadow.y }),
                    None,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
            }
        }
        Ok(())
    }
}

/// 무늬 한 장의 한 변.
const GRAIN: usize = 256;

/// WinUI의 아크릴 무늬처럼 여섯 단계 회색의 점들: 가운데 밝기가 가장 많습니다.
fn grain_dots() -> Vec<u32> {
    let mut seed = 0x2545_F491u32;
    (0..GRAIN * GRAIN)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let grey = 51 * (seed >> 8 & 0x1f).count_ones();
            0xFF00_0000 | grey << 16 | grey << 8 | grey
        })
        .collect()
}

/// Windows 화면의 언어 (BCP 47).
fn ui_language() -> String {
    let (mut count, mut size) = (0, 0);
    // SAFETY: 크기를 먼저 묻고 그 크기의 버퍼를 넘깁니다.
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut size).is_ok() && size > 1 {
            let mut names = vec![0u16; size as usize];
            if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(PWSTR(names.as_mut_ptr())), &mut size).is_ok() {
                let end = names.iter().position(|c| *c == 0).unwrap_or(0);
                return String::from_utf16_lossy(&names[..end]);
            }
        }
    }
    "en-US".into()
}

fn has(fonts: &IDWriteFontCollection, family: &str) -> bool {
    let (mut index, mut exists) = (0, BOOL(0));
    // SAFETY: 지역 변수에 대한 출력 포인터.
    unsafe { fonts.FindFamilyName(&HSTRING::from(family), &mut index, &mut exists) }.is_ok() && exists.as_bool()
}

/// WinUI의 자동 글꼴: 언어마다 Windows가 정한 화면 글꼴 (한국어는 맑은 고딕). 그것이 Segoe UI인
/// 언어에서는 Windows 11의 새 Segoe UI Variable을 씁니다.
fn text_font(locale: &str, fonts: &IDWriteFontCollection) -> String {
    let family = LanguageFontGroup::CreateLanguageFontGroup(&HSTRING::from(locale))
        .and_then(|g| g.UITextFont()?.FontFamily())
        .map(|f| f.to_string())
        .unwrap_or_else(|_| "Segoe UI".into());
    if family == "Segoe UI" && has(fonts, "Segoe UI Variable") {
        return "Segoe UI Variable".into();
    }
    family
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Row, menu};

    /// 글의 폭은 메뉴의 폭이 됩니다. WinUI처럼 글자쌍의 간격을 좁혀야(커닝) 찍어 잰 폭이 나옵니다.
    #[test]
    fn a_menu_is_as_wide_as_winuis() {
        use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        // SAFETY: 이 스레드의 큐.
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = Gfx::new(&Compositor::new().unwrap()).unwrap();
        // 잰 폭은 맑은 고딕의 것: 다른 언어의 Windows(CI)에는 견줄 값이 없습니다.
        if !ui_language().starts_with("ko") {
            return;
        }
        for (text, chevron, scale, width) in [
            ("C:\\Users\\me\\Downloads", false, 1.25, 286),
            ("C:\\Users\\me\\Downloads", false, 1.5, 344),
            ("홍길동의 iPhone · iPhone 16 Pro", true, 1.25, 380),
            ("홍길동의 iPhone · iPhone 16 Pro", true, 1.5, 456),
            ("주변 기기를 찾는 중…", false, 1.25, 247),
            ("주변 기기를 찾는 중…", false, 1.5, 297),
        ] {
            let row = Row::Item {
                text: gfx.measure(Face::Text, text),
                indent: true,
                chevron,
            };
            assert_eq!(menu(&[row], true, (12.0, 12.0), Scale(scale)).size.0, width, "{text} at {scale}");
        }
    }
}
