//! 메뉴를 열 자리: 점에 붙이거나 점을 가운데로, 하위 메뉴는 부모 줄 옆에. 모두 물리 픽셀입니다.
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

use crate::layout::{Rect, Scale};
use crate::style::{ANCHOR_GAP, OVERLAP};

/// 메뉴와 작업 표시줄 사이 (유효 픽셀): Windows 11의 플라이아웃이 두는 거리.
const GAP: f32 = 12.0;

/// 메뉴가 붙는 점과 거기서 뻗는 방향.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub x: i32,
    pub y: i32,
    /// 점 위로, 점 왼쪽으로 뻗습니다.
    pub up: bool,
    pub leftward: bool,
    /// 점이 곧 메뉴의 모서리입니다 (띄우지 않음).
    pub exact: bool,
}

/// 화면: 전체와 작업 표시줄을 뺀 곳, 배율.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub full: Rect,
    pub work: Rect,
    pub scale: Scale,
}

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// x, y가 있는 (가장 가까운) 화면.
pub fn screen_at(x: i32, y: i32) -> Screen {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut dpi, mut unused) = (96u32, 0u32);
    // SAFETY: info는 호출에 맞는 크기이고 DPI 출력 포인터는 지역 변수입니다.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused);
        let _ = GetMonitorInfoW(monitor, &mut info);
    }
    Screen {
        full: rect(info.rcMonitor),
        work: rect(info.rcWork),
        scale: Scale::of(dpi),
    }
}

/// x, y에 요청한 메뉴의 기준점. 작업 영역 밖의 점은 작업 표시줄 위이므로 가장자리에서 GAP만큼
/// 안으로 옮깁니다. 트레이 메뉴처럼 화면 아래쪽의 점이면 위로, 위쪽이면 아래로, 오른쪽 절반이면
/// 왼쪽으로, 아니면 오른쪽으로 엽니다.
pub fn corner(x: i32, y: i32, on: &Screen) -> Anchor {
    let (work, gap) = (on.work, on.scale.px(GAP));
    let inside = |v: i32, from: i32, to: i32| {
        if v >= to {
            to - gap
        } else if v < from {
            from + gap
        } else {
            v
        }
    };
    let x = inside(x, work.x, work.right());
    let y = inside(y, work.y, work.bottom());
    Anchor {
        x,
        y,
        up: y > work.y + work.h / 2,
        leftward: x > work.x + work.w / 2,
        exact: false,
    }
}

/// size의 메뉴가 x, y를 가운데로 열리게 할 기준점: 안 맞으면 작업 영역 가장자리 안으로 들이고,
/// 아래에 spare만큼 비워 둡니다 (보는 동안 늘어나는 목록은 아래로 늘어납니다).
pub fn centre(x: i32, y: i32, size: (i32, i32), spare: i32, work: Rect) -> Anchor {
    Anchor {
        x: (x - size.0 / 2).clamp(work.x, (work.right() - size.0).max(work.x)),
        y: (y - size.1 / 2).clamp(work.y, (work.bottom() - size.1 - spare).max(work.y)),
        up: false,
        leftward: false,
        exact: true,
    }
}

impl Anchor {
    /// 이 점에 붙은 size의 메뉴 자리. 화면을 벗어나면 안으로 들입니다.
    pub fn place(&self, size: (i32, i32), on: &Screen) -> Rect {
        // WinUI의 기준점은 1x1 유효 픽셀짜리 요소이고, 메뉴는 그 위나 아래로 조금 떨어져 열립니다.
        let (unit, gap) = if self.exact { (0.0, 0.0) } else { (1.0, ANCHOR_GAP) };
        let x = if self.leftward { self.x + on.scale.px(unit) - size.0 } else { self.x };
        let y = if self.up {
            self.y - on.scale.px(gap) - size.1
        } else {
            self.y + on.scale.px(unit + gap)
        };
        fit(Rect::new(x, y, size.0, size.1), on.full)
    }
}

fn fit(r: Rect, full: Rect) -> Rect {
    let h = r.h.min(full.h);
    Rect::new(
        r.x.clamp(full.x, (full.right() - r.w).max(full.x)),
        r.y.clamp(full.y, full.bottom() - h),
        r.w,
        h,
    )
}

/// 부모 메뉴의 줄 row(화면에서의 자리)에서 여는 하위 메뉴의 자리와, 위로 뻗었는지. 오른쪽에 조금
/// 겹쳐 열고, 자리가 없으면 왼쪽에, 아래로 자리가 없으면 줄의 아래쪽에 맞춰 위로 엽니다.
pub fn beside(row: Rect, size: (i32, i32), on: &Screen) -> (Rect, bool) {
    let overlap = on.scale.px(OVERLAP);
    let right = row.right() - overlap;
    let left = row.x + overlap - size.0;
    let x = if right + size.0 <= on.full.right() {
        right
    } else if left >= on.full.x {
        left
    } else {
        on.full.right() - size.0
    };
    let up = row.y + size.1 > on.full.bottom() && row.bottom() - size.1 >= on.full.y;
    let y = if up { row.bottom() - size.1 } else { row.y };
    (fit(Rect::new(x, y, size.0, size.1), on.full), up)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(scale: f64) -> Screen {
        Screen {
            full: Rect::new(0, 0, 3840, 2160),
            work: Rect::new(0, 0, 3840, 2100),
            scale: Scale(scale),
        }
    }

    /// WinUI의 메뉴를 찍어 잰 자리들 (배율 125 %).
    #[test]
    fn menus_open_where_winui_opens_them() {
        let s = screen(1.25);
        let down = corner(1400, 450, &s).place((286, 543), &s);
        assert_eq!(down, Rect::new(1400, 456, 286, 543));
        let up = corner(1400, 1300, &s).place((286, 543), &s);
        assert_eq!(up.bottom(), 1295);
        // 넷째 줄(1401, 543, 284x40)의 하위 메뉴.
        assert_eq!(
            beside(Rect::new(1401, 543, 284, 40), (213, 212), &s),
            (Rect::new(1680, 543, 213, 212), false)
        );
    }

    #[test]
    fn a_point_on_the_taskbar_moves_inside() {
        let s = screen(1.25);
        let a = corner(3700, 2150, &s);
        assert_eq!((a.x, a.y, a.up, a.leftward), (3700, 2085, true, true));
        assert_eq!(corner(3850, 40, &s).x, 3825);
    }

    #[test]
    fn a_sub_menu_turns_where_there_is_no_room() {
        let s = screen(1.0);
        let (r, up) = beside(Rect::new(3600, 2000, 200, 32), (150, 400), &s);
        assert_eq!((r, up), (Rect::new(3454, 1632, 150, 400), true));
        let (r, _) = beside(Rect::new(100, 100, 200, 32), (150, 400), &s);
        assert_eq!(r, Rect::new(296, 100, 150, 400));
    }

    #[test]
    fn a_centred_menu_stays_in_the_work_area_with_room_to_grow() {
        let work = Rect::new(0, 0, 1000, 800);
        let a = centre(990, 790, (200, 100), 64, work);
        assert_eq!((a.x, a.y), (800, 636));
        let a = centre(500, 400, (200, 100), 64, work);
        assert_eq!((a.x, a.y), (400, 350));
    }

    #[test]
    fn a_menu_taller_than_the_screen_fills_it() {
        let s = screen(1.0);
        let r = corner(100, 2000, &s).place((200, 3000), &s);
        assert_eq!((r.y, r.h), (0, 2160));
    }
}
