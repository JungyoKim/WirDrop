//! WinUI 3 메뉴의 치수와 색. 값은 microsoft-ui-xaml 2.7.2(MIT)의 MenuFlyout_themeresources.xaml,
//! Common_themeresources_any.xaml, DropShadowRecipe.h에서 옮겼습니다. 치수는 모두 유효 픽셀입니다.
use std::sync::atomic::{AtomicU8, Ordering};

use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Gdi::{
    COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, SYS_COLOR_INDEX,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
use windows::core::w;

/// 메뉴 판: 테두리, 위아래 여백, 모서리, 가장 작은 폭과 높이.
pub const BORDER: f32 = 1.0;
pub const PANEL_PADDING: f32 = 2.0;
pub const RADIUS: f32 = 8.0;
pub const MIN_WIDTH: f32 = 96.0;
pub const MIN_HEIGHT: f32 = 32.0;
/// 줄: 바깥 여백, 마우스로 연 메뉴의 안쪽 여백(왼, 위, 오른, 아래), 채움의 모서리.
pub const ROW_MARGIN: (f32, f32) = (4.0, 2.0);
pub const ROW_PADDING: (f32, f32, f32, f32) = (11.0, 4.0, 11.0, 5.0);
pub const ROW_RADIUS: f32 = 4.0;
/// 아이콘 상자, 아이콘 줄의 글이 물러나는 거리, 하위 메뉴 꺾쇠의 바깥 여백.
pub const ICON: f32 = 16.0;
pub const ICON_COLUMN: f32 = 28.0;
pub const CHEVRON_MARGIN: (f32, f32) = (24.0, -1.0);
/// 구분선의 굵기와 위아래 여백.
pub const SEPARATOR: f32 = 1.0;
pub const SEPARATOR_MARGIN: f32 = 1.0;
/// 줄 전체를 두르는 키보드 포커스 테두리: 바깥선과 안쪽 선의 굵기, 모서리.
pub const FOCUS: (f32, f32) = (2.0, 1.0);
pub const FOCUS_RADIUS: f32 = 5.0;
/// 메뉴가 기준점에서 떨어지는 거리, 하위 메뉴가 부모 줄에 겹치는 거리.
pub const ANCHOR_GAP: f32 = 4.0;
pub const OVERLAP: f32 = 4.0;
/// 그림자가 보이는 창의 둘레 (왼, 위, 오른, 아래).
pub const INSETS: (f32, f32, f32, f32) = (10.0, 2.0, 10.0, 18.0);

/// Segoe Fluent Icons의 CheckMark, RadioBullet, 하위 메뉴 꺾쇠, 지우기.
pub const CHECK: char = '\u{E73E}';
pub const DOT: char = '\u{E915}';
pub const CHEVRON_GLYPH: char = '\u{E974}';
pub const CLEAR_GLYPH: char = '\u{E894}';

const fn argb(v: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((v >> 16) & 0xff) as f32 / 255.0,
        g: ((v >> 8) & 0xff) as f32 / 255.0,
        b: (v & 0xff) as f32 / 255.0,
        a: (v >> 24) as f32 / 255.0,
    }
}

/// 메뉴 뒤에 깔리는 데스크톱 아크릴: 물들이는 색과 그 세기, 밝기를 정하는 세기.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Acrylic {
    pub tint: D2D1_COLOR_F,
    pub tint_opacity: f32,
    pub luminosity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// 고대비: 줄을 고르면 글도 바뀌고 아크릴과 그림자가 없습니다.
    pub contrast: bool,
    pub text: D2D1_COLOR_F,
    pub hot_text: D2D1_COLOR_F,
    pub disabled: D2D1_COLOR_F,
    pub chevron: D2D1_COLOR_F,
    pub hot_chevron: D2D1_COLOR_F,
    pub pressed_chevron: D2D1_COLOR_F,
    pub hover: D2D1_COLOR_F,
    pub pressed: D2D1_COLOR_F,
    pub separator: D2D1_COLOR_F,
    pub border: D2D1_COLOR_F,
    pub focus: (D2D1_COLOR_F, D2D1_COLOR_F),
    pub acrylic: Acrylic,
    /// 아크릴을 쓰지 못할 때의 단색.
    pub fallback: D2D1_COLOR_F,
}

const DARK: Theme = Theme {
    dark: true,
    contrast: false,
    text: argb(0xFFFF_FFFF),
    hot_text: argb(0xFFFF_FFFF),
    disabled: argb(0x5DFF_FFFF),
    chevron: argb(0xC5FF_FFFF),
    hot_chevron: argb(0xC5FF_FFFF),
    pressed_chevron: argb(0x87FF_FFFF),
    hover: argb(0x0FFF_FFFF),
    pressed: argb(0x0AFF_FFFF),
    separator: argb(0x15FF_FFFF),
    border: argb(0x3300_0000),
    focus: (argb(0xFFFF_FFFF), argb(0xB300_0000)),
    acrylic: Acrylic {
        tint: argb(0xFF2C_2C2C),
        tint_opacity: 0.15,
        luminosity: 0.96,
    },
    fallback: argb(0xFF2C_2C2C),
};

const LIGHT: Theme = Theme {
    dark: false,
    contrast: false,
    text: argb(0xE400_0000),
    hot_text: argb(0xE400_0000),
    disabled: argb(0x5C00_0000),
    chevron: argb(0x9E00_0000),
    hot_chevron: argb(0x9E00_0000),
    pressed_chevron: argb(0x7200_0000),
    hover: argb(0x0900_0000),
    pressed: argb(0x0600_0000),
    separator: argb(0x0F00_0000),
    border: argb(0x0F00_0000),
    focus: (argb(0xE400_0000), argb(0xB3FF_FFFF)),
    acrylic: Acrylic {
        tint: argb(0xFFFC_FCFC),
        tint_opacity: 0.0,
        luminosity: 0.85,
    },
    fallback: argb(0xFFF9_F9F9),
};

fn system(index: SYS_COLOR_INDEX) -> D2D1_COLOR_F {
    // SAFETY: 평범한 조회.
    let v = unsafe { GetSysColor(index) };
    argb(0xFF00_0000 | (v & 0xff) << 16 | (v & 0xff00) | (v >> 16) & 0xff)
}

fn high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: hc는 그 크기의 지역 변수.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some((&mut hc as *mut HIGHCONTRASTW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        )
    };
    read.is_ok() && hc.dwFlags.contains(HCF_HIGHCONTRASTON)
}

/// 작업 표시줄이 밝은 테마인지. 트레이 메뉴는 앱이 아니라 작업 표시줄을 따릅니다.
fn taskbar_is_light() -> bool {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: value와 size가 DWORD를 가리킵니다.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    status.is_ok() && value != 0
}

/// 견본이 정한 테마: 0은 Windows를 따름, 1은 어두움, 2는 밝음.
static FORCED: AtomicU8 = AtomicU8::new(0);

/// 견본과 비교 촬영에서 테마를 정해 둡니다. 앱은 쓰지 않습니다.
#[doc(hidden)]
pub fn force_theme(light: bool) {
    FORCED.store(if light { 2 } else { 1 }, Ordering::Relaxed);
}

impl Theme {
    /// 지금 Windows의 모습.
    pub fn now() -> Theme {
        if high_contrast() {
            let (window, text, hot, hot_text, gray) = (
                system(COLOR_WINDOW),
                system(COLOR_WINDOWTEXT),
                system(COLOR_HIGHLIGHT),
                system(COLOR_HIGHLIGHTTEXT),
                system(COLOR_GRAYTEXT),
            );
            return Theme {
                dark: window.r + window.g + window.b < 1.5,
                contrast: true,
                text,
                hot_text,
                disabled: gray,
                chevron: text,
                hot_chevron: hot_text,
                pressed_chevron: hot_text,
                hover: hot,
                pressed: hot,
                separator: text,
                border: text,
                focus: (text, window),
                acrylic: DARK.acrylic,
                fallback: window,
            };
        }
        let light = match FORCED.load(Ordering::Relaxed) {
            1 => false,
            2 => true,
            _ => taskbar_is_light(),
        };
        if light { LIGHT } else { DARK }
    }

    /// 깊이 depth(0이 처음 연 메뉴)의 그림자들.
    pub fn shadows(&self, depth: usize) -> Vec<Shadow> {
        let e = (32.0 + 8.0 * depth as f32) / 2.0;
        let directional = |opacity| Shadow {
            blur: e,
            y: e / 2.0,
            opacity,
        };
        if self.contrast {
            Vec::new()
        } else if e <= 16.0 {
            vec![directional(if self.dark { 0.26 } else { (e / 100.0 + 0.06).min(0.14) })]
        } else {
            let (ambient, main) = if self.dark { (0.37, 0.37) } else { (0.15, 0.19) };
            vec![
                Shadow {
                    blur: e / 3.0,
                    y: 2.0,
                    opacity: ambient,
                },
                directional(main),
            ]
        }
    }
}

/// 키보드가 들어 있는 입력 상자의 모습.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputLook {
    pub fill: D2D1_COLOR_F,
    pub stroke: D2D1_COLOR_F,
    /// 아래의 강조선과 그 굵기.
    pub accent: D2D1_COLOR_F,
    pub foot: f32,
    pub selection: D2D1_COLOR_F,
    pub selected_text: D2D1_COLOR_F,
    pub caret: D2D1_COLOR_F,
}

impl InputLook {
    pub fn now(theme: &Theme) -> InputLook {
        if theme.contrast {
            return InputLook {
                fill: theme.fallback,
                stroke: theme.hover,
                accent: theme.hover,
                foot: 2.0,
                selection: theme.hover,
                selected_text: theme.hot_text,
                caret: theme.text,
            };
        }
        let settings = UISettings::new();
        let accent = |kind, fallback| {
            settings
                .as_ref()
                .ok()
                .and_then(|s| s.GetColorValue(kind).ok())
                .map_or(argb(fallback), |c| argb(u32::from_be_bytes([255, c.R, c.G, c.B])))
        };
        let selection = accent(UIColorType::Accent, 0xFF00_78D4);
        // 커서는 뒤의 색을 뒤집은 색입니다.
        if theme.dark {
            InputLook {
                fill: argb(0xB31E_1E1E),
                stroke: argb(0x12FF_FFFF),
                accent: accent(UIColorType::AccentLight2, 0xFF4C_C2FF),
                foot: 2.0,
                selection,
                selected_text: argb(0xFFFF_FFFF),
                caret: argb(0xFFDC_DCDC),
            }
        } else {
            InputLook {
                fill: argb(0xFFFF_FFFF),
                stroke: argb(0x0F00_0000),
                accent: accent(UIColorType::AccentDark1, 0xFF00_5FB8),
                foot: 2.0,
                selection,
                selected_text: argb(0xFFFF_FFFF),
                caret: argb(0xFF00_0000),
            }
        }
    }
}

/// 메뉴 아래의 그림자 한 겹: 번지는 거리, 아래로 내려온 거리, 세기.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub blur: f32,
    pub y: f32,
    pub opacity: f32,
}
