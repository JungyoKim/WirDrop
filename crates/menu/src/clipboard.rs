//! 입력 상자의 복사와 붙여넣기: 클립보드의 글.
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::core::Result;

/// 클립보드를 여는 동안: 놓으면 닫힙니다.
struct Opened;

impl Opened {
    fn by(owner: HWND) -> Result<Opened> {
        // SAFETY: 우리 창. Drop이 닫습니다.
        unsafe { OpenClipboard(Some(owner)) }.map(|()| Opened)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: 우리가 열었습니다.
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

pub fn put(owner: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let done = (|| -> Result<()> {
        let _open = Opened::by(owner)?;
        // SAFETY: 글이 들어갈 만큼 잡은 메모리에 쓰고, 넘긴 뒤로는 클립보드의 것입니다.
        unsafe {
            EmptyClipboard()?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
            let to = GlobalLock(memory).cast::<u16>();
            if !to.is_null() {
                to.copy_from_nonoverlapping(wide.as_ptr(), wide.len());
                let _ = GlobalUnlock(memory);
            }
            SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(memory.0)))?;
        }
        Ok(())
    })();
    if let Err(e) = done {
        tracing::warn!("menu: the clipboard: {e}");
    }
}

pub fn get(owner: HWND) -> Option<String> {
    let _open = Opened::by(owner).ok()?;
    // SAFETY: 클립보드가 열려 있는 동안 읽기만 하고, 그 크기를 넘지 않습니다.
    unsafe {
        let memory = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0.into()).ok()?.0);
        let from = GlobalLock(memory).cast::<u16>();
        if from.is_null() {
            return None;
        }
        let units = std::slice::from_raw_parts(from, GlobalSize(memory) / 2);
        let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
        let text = String::from_utf16_lossy(&units[..end]);
        let _ = GlobalUnlock(memory);
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 사용자의 클립보드를 건드리지 않게 제 클립보드가 있는 창 스테이션에서 돕니다.
    #[test]
    #[ignore = "moves the whole process to its own window station: run it alone"]
    fn what_is_put_comes_back() {
        use windows::Win32::System::StationsAndDesktops::{
            CreateDesktopW, CreateWindowStationW, DESKTOP_CONTROL_FLAGS, SetProcessWindowStation, SetThreadDesktop,
        };
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE};
        use windows::core::{PCWSTR, w};
        const GENERIC_ALL: u32 = 0x1000_0000;
        // SAFETY: 시험용 스테이션과 데스크톱을 만들어 이 프로세스와 스레드를 옮깁니다.
        let owner = unsafe {
            let station = CreateWindowStationW(PCWSTR::null(), 0, GENERIC_ALL, None).unwrap();
            SetProcessWindowStation(station).unwrap();
            let desktop = CreateDesktopW(w!("wirdrop"), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL, None).unwrap();
            SetThreadDesktop(desktop).unwrap();
            let (class, style) = (w!("STATIC"), WINDOW_STYLE(0));
            CreateWindowExW(WINDOW_EX_STYLE(0), class, None, style, 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap()
        };
        for text in ["MY-PC", "한글 이름 😀", ""] {
            put(owner, text);
            assert_eq!(get(owner).as_deref(), Some(text));
        }
    }
}
