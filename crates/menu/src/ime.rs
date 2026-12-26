//! 한글 같은 글자를 조합하는 입력기(IME)와 입력 상자를 잇습니다. 조합 중인 글자는 우리가 상자 안에
//! 그리고, 후보 창(한자 따위)만 입력기가 커서 아래에 띄웁니다.
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC, IACE_DEFAULT, IME_COMPOSITION_STRING,
    ImmAssociateContextEx, ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

use crate::edit::Edit;
use crate::layout::Rect;

/// 창의 입력기를 켜고 끕니다.
pub fn enable(host: HWND, on: bool) {
    // SAFETY: 우리 창.
    unsafe {
        let _ = ImmAssociateContextEx(host, HIMC::default(), if on { IACE_DEFAULT } else { 0 });
    }
}

/// 입력기에게 커서의 화면 자리를 알립니다: 보이지 않는 주인 창을 거기에 두고, 후보 창은 상자를 피해
/// 뜹니다.
pub fn place(host: HWND, caret: Rect, input: Rect) {
    // SAFETY: 우리 창과 그 입력 문맥. 구조체들은 지역 변수입니다.
    unsafe {
        let _ = SetWindowPos(host, None, caret.x, caret.y, 1, 1, SWP_NOACTIVATE | SWP_NOZORDER);
        let context = ImmGetContext(host);
        if context.is_invalid() {
            return;
        }
        let _ = ImmSetCompositionWindow(
            context,
            &COMPOSITIONFORM {
                dwStyle: CFS_POINT,
                ptCurrentPos: POINT { x: 0, y: 0 },
                ..Default::default()
            },
        );
        let _ = ImmSetCandidateWindow(
            context,
            &CANDIDATEFORM {
                dwIndex: 0,
                dwStyle: CFS_EXCLUDE,
                ptCurrentPos: POINT { x: 0, y: caret.h },
                rcArea: RECT {
                    left: 0,
                    top: input.y - caret.y,
                    right: 1,
                    bottom: input.bottom() - caret.y,
                },
            },
        );
        let _ = ImmReleaseContext(host, context);
    }
}

fn string(context: HIMC, which: IME_COMPOSITION_STRING) -> Vec<u16> {
    // SAFETY: 크기(바이트)를 먼저 묻고 그 크기의 버퍼를 넘깁니다.
    unsafe {
        let bytes = ImmGetCompositionStringW(context, which, None, 0).max(0) as u32;
        let mut units = vec![0u16; bytes as usize / 2];
        ImmGetCompositionStringW(context, which, Some(units.as_mut_ptr().cast()), bytes);
        units
    }
}

/// WM_IME_COMPOSITION: 확정된 글자와 조합 중인 글자를 edit에 넣습니다.
pub fn composition(host: HWND, changed: LPARAM, edit: &mut Edit) {
    let changed = changed.0 as u32;
    // SAFETY: 우리 창의 입력 문맥.
    unsafe {
        let context = ImmGetContext(host);
        if context.is_invalid() {
            return;
        }
        if changed & GCS_RESULTSTR.0 != 0 {
            edit.composed(&string(context, GCS_RESULTSTR));
        }
        if changed & GCS_COMPSTR.0 != 0 {
            let text = string(context, GCS_COMPSTR);
            // 한글 입력기는 커서를 0으로 알리지만, 커서는 조합 중인 한 글자의 뒤에 있습니다.
            let cursor = match ImmGetCompositionStringW(context, GCS_CURSORPOS, None, 0).max(0) as usize {
                0 if text.len() == 1 => 1,
                at => at,
            };
            if !text.is_empty() || edit.composing().is_some() {
                edit.compose(&text, cursor);
            }
        }
        let _ = ImmReleaseContext(host, context);
    }
}
