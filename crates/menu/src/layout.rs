//! 메뉴의 줄을 WinUI와 같은 픽셀에 놓기. WinUI는 유효 픽셀(f32)로 셈하면서 단계마다 물리 픽셀에
//! 맞춥니다. 어디서 맞추는지에 따라 배율 125 %, 150 %에서 한 픽셀씩 달라지므로, 그 순서
//! (CFrameworkElement::MeasureCore와 ArrangeCore)를 그대로 따릅니다.
use crate::style::*;

/// 배율 (물리 픽셀 / 유효 픽셀)과 WinUI의 반올림.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale(pub f64);

impl Scale {
    pub fn of(dpi: u32) -> Scale {
        Scale(f64::from(dpi) / 96.0)
    }

    /// 유효 픽셀을 가장 가까운 물리 픽셀에 맞춘 값 (유효 픽셀로).
    pub fn round(self, v: f32) -> f32 {
        ((f64::from(v) * self.0 + 0.5).floor() / self.0) as f32
    }

    /// 물리 픽셀 위로 올림한 값 (유효 픽셀로): 글의 크기.
    pub fn ceil(self, v: f32) -> f32 {
        ((f64::from(v) * self.0 - 1e-3).ceil() / self.0) as f32
    }

    /// 물리 픽셀 수.
    pub fn px(self, v: f32) -> i32 {
        (f64::from(v) * self.0).round() as i32
    }

    pub fn px_ceil(self, v: f32) -> i32 {
        (f64::from(v) * self.0 - 1e-3).ceil() as i32
    }
}

/// 물리 픽셀 사각형.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn has(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn moved(&self, dx: i32, dy: i32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w, self.h)
    }
}

/// 배치할 줄: 글의 크기(유효 픽셀)와 붙는 것들.
#[derive(Clone, Copy, Debug)]
pub enum Row {
    Separator,
    Item {
        text: (f32, f32),
        /// 글이 아이콘 열을 지나 시작합니다. 제목 줄은 아이콘 자리에서 시작합니다.
        indent: bool,
        chevron: bool,
    },
}

/// 놓인 줄 (메뉴의 왼쪽 위에서부터의 물리 픽셀).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// 줄 전체의 자리.
    pub slot: Rect,
    /// 가리키면 칠해지고 누를 수 있는 곳. 구분선이면 그 선.
    pub fill: Rect,
    pub text: (i32, i32),
    pub icon: (i32, i32),
    pub chevron: (i32, i32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub size: (i32, i32),
    /// 테두리의 굵기.
    pub border: i32,
    pub rows: Vec<Place>,
}

/// 메뉴 하나를 놓습니다. chevron은 꺾쇠 글자의 크기, min_width는 메뉴의 가장 작은 폭(유효 픽셀).
pub fn menu(rows: &[Row], icons: bool, chevron: (f32, f32), s: Scale) -> Layout {
    let (mx, my) = ROW_MARGIN;
    let (pl, pt, pr, pb) = ROW_PADDING;
    let border = s.round(BORDER);
    // 재기: 줄마다 원하는 크기.
    let measured: Vec<(f32, f32)> = rows
        .iter()
        .map(|row| match *row {
            Row::Separator => (0.0, s.round(SEPARATOR) + s.round(2.0 * SEPARATOR_MARGIN)),
            Row::Item { text, indent, chevron: sub } => {
                let column = if indent && icons { s.round(ICON_COLUMN) } else { 0.0 };
                let mut w = column + s.ceil(text.0);
                let mut h = s.ceil(text.1);
                if icons && indent {
                    (w, h) = (w.max(ICON), h.max(ICON));
                }
                if sub {
                    w += s.round(CHEVRON_MARGIN.0) + s.ceil(chevron.0);
                    h = h.max(s.ceil(chevron.1) + s.round(CHEVRON_MARGIN.1));
                }
                (s.round(w + (pl + pr)) + s.round(2.0 * mx), s.round(h + (pt + pb)) + s.round(2.0 * my))
            }
        })
        .collect();
    let inner = measured.iter().fold(0.0f32, |a, m| a.max(m.0));
    let width = (inner + 2.0 * border).max(s.round(MIN_WIDTH));
    let inner = width - 2.0 * border;
    let content: f32 = measured.iter().map(|m| m.1).sum();
    let height = (content + s.round(2.0 * PANEL_PADDING) + 2.0 * border).max(s.round(MIN_HEIGHT));
    // 놓기.
    let mut y = s.round(border + PANEL_PADDING);
    let places = rows
        .iter()
        .zip(&measured)
        .map(|(row, m)| {
            let top = s.round(y);
            y += m.1;
            let slot = Rect::new(s.px(border), s.px(top), s.px(inner), s.px(m.1));
            match *row {
                Row::Separator => Place {
                    slot,
                    fill: Rect::new(
                        s.px(border),
                        slot.y + s.px(s.round(SEPARATOR_MARGIN)),
                        s.px(inner),
                        s.px(s.round(SEPARATOR)),
                    ),
                    ..Place::default()
                },
                Row::Item { text, indent, .. } => {
                    let (fx, fy) = (s.round(mx), s.round(my));
                    let (fw, fh) = (inner - s.round(2.0 * mx), m.1 - s.round(2.0 * my));
                    let fill = Rect::new(slot.x + s.px(fx), slot.y + s.px(fy), s.px(fw), s.px(fh));
                    // 안쪽 칸: 여백은 반올림하지 않은 채 빼고, 칸의 자리와 크기를 반올림합니다.
                    let (cx, cy, ch) = (s.round(pl), s.round(pt), s.round(fh - (pt + pb)));
                    let middle = |h: f32| s.px(s.round(cy + ((ch - h) / 2.0).max(0.0)));
                    let column = if indent && icons { ICON_COLUMN } else { 0.0 };
                    // 하위 메뉴 줄은 안쪽 격자가 한 겹 더 있어 그 폭부터 반올림합니다.
                    let mark = s.round(CHEVRON_MARGIN.0) + s.ceil(chevron.0);
                    let column_end = s.round(s.round(fw - (pl + pr)) - mark);
                    let chevron_x = s.px(cx) + s.px(s.round(column_end + CHEVRON_MARGIN.0));
                    Place {
                        slot,
                        fill,
                        text: (fill.x + s.px(s.round(cx + column)), fill.y + middle(s.ceil(text.1))),
                        icon: (fill.x + s.px(cx), fill.y + middle(ICON)),
                        chevron: (
                            fill.x + chevron_x,
                            fill.y + s.px(s.round(cy + ((ch - CHEVRON_MARGIN.1 - s.ceil(chevron.1)) / 2.0).max(0.0))),
                        ),
                    }
                }
            }
        })
        .collect();
    Layout {
        size: (s.px(width), s.px(height)),
        border: s.px(border),
        rows: places,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tray() -> Vec<Row> {
        let item = |chevron| Row::Item {
            text: (100.0, 18.62),
            indent: true,
            chevron,
        };
        use Row::Separator as S;
        vec![
            item(false),
            S,
            item(false),
            item(true),
            item(false),
            item(false),
            S,
            item(false),
            item(true),
            item(true),
            S,
            item(true),
            item(false),
            S,
            item(false),
            item(false),
            item(false),
        ]
    }

    /// WinUI의 메뉴를 찍어 잰 픽셀과 같은 자리: 125 %.
    #[test]
    fn rows_sit_where_winui_puts_them_at_125() {
        let l = menu(&tray(), true, (12.0, 12.0), Scale(1.25));
        assert_eq!(l.size.1, 543);
        assert_eq!(l.border, 1);
        assert_eq!(l.rows[0].slot.y, 3);
        assert_eq!((l.rows[0].fill.y, l.rows[0].fill.h), (6, 35));
        assert_eq!(l.rows[0].fill.x, 6);
        assert_eq!((l.rows[1].slot.h, l.rows[1].fill.y, l.rows[1].fill.h), (4, 44, 1));
        assert!(l.rows.iter().filter(|r| r.fill.h > 2).all(|r| r.slot.h == 40));
    }

    /// 150 %에서는 줄이 47, 구분선 자리가 5픽셀.
    #[test]
    fn rows_sit_where_winui_puts_them_at_150() {
        let l = menu(&tray(), true, (12.0, 12.0), Scale(1.5));
        assert_eq!(l.size.1, 641);
        assert_eq!(l.border, 2);
        let lines: Vec<i32> = l.rows.iter().filter(|r| r.fill.h == 2).map(|r| r.fill.y).collect();
        assert_eq!(lines, [54, 247, 393, 492]);
        assert_eq!(l.rows[2].slot.h, 47);
    }

    /// 꺾쇠의 가로 자리: 폭 286과 213픽셀인 메뉴를 찍어 잰 것.
    #[test]
    fn the_chevron_rounds_like_winuis_nested_grid() {
        let at = |text: f32| {
            let row = Row::Item {
                text: (text, 18.62),
                indent: true,
                chevron: true,
            };
            let l = menu(&[row], true, (12.0, 12.0), Scale(1.25));
            (l.size.0, l.rows[0].chevron.0 - l.rows[0].fill.x)
        };
        assert_eq!(at(132.5), (286, 245));
        assert_eq!(at(74.6), (213, 173));
    }

    #[test]
    fn a_narrow_menu_keeps_the_least_size() {
        let row = Row::Item {
            text: (4.0, 18.62),
            indent: true,
            chevron: false,
        };
        let l = menu(&[row], false, (12.0, 12.0), Scale(1.0));
        assert_eq!(l.size, (96, 38));
    }
}
