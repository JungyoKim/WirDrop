//! 클립보드에 있는 것을 보낼 것으로 바꿉니다 (트레이 메뉴의 "클립보드 보내기").
//!
//! 복사한 파일은 그 파일 그대로, 글자가 통째로 웹 주소 하나면 링크로 보냅니다. 나머지 글자와
//! 그림은 AirDrop이 파일로 받으므로 임시 파일로 만듭니다: 글자는 iPhone의 메모가 보내는 것처럼 .txt,
//! 그림은 화면 캡처처럼 .png. 글자와 그림이 함께 있으면(표 계산 앱의 셀) 글자를 고릅니다.
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use windows::Win32::Foundation::{GENERIC_WRITE, HGLOBAL, HWND};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapEncoderNoCache, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::HSTRING;

use super::{CF_DIB, CF_HDROP, CF_UNICODETEXT, com, open, png_format};
use crate::ipc::Goods;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// 이보다 긴 글자는 주소로 보지 않습니다 (브라우저도 이쯤에서 자릅니다).
const MAX_LINK: usize = 8 << 10;
/// 만들어 둔 임시 파일을 두는 시간: 실패한 보내기를 다시 보낼 수 있게 남겨 둔 것입니다.
const KEEP_FOR: Duration = Duration::from_secs(3600);

/// 클립보드에 있던 것.
#[derive(Debug, PartialEq)]
enum Copied {
    Files(Vec<PathBuf>),
    Text(String),
    /// 앱이 올린 PNG 그대로.
    Png(Vec<u8>),
    /// CF_DIB: 파일 머리가 없는 비트맵.
    Dib(Vec<u8>),
}

/// 보낼 수 있는 것이 클립보드에 있는지. 열지 않고 꼴만 봅니다.
pub fn has_something() -> bool {
    [CF_HDROP, CF_UNICODETEXT, png_format(), CF_DIB].into_iter().any(available)
}

/// 클립보드에 있는 것을 보낼 것으로. 보낼 수 있는 것이 없으면 None. 복사한 앱이 그제야 내용을 만들
/// 수도 있어(지연 렌더링) 화면을 그리는 스레드에서 부르지 않습니다.
pub fn read() -> io::Result<Option<Goods>> {
    let dir = temp_dir();
    tidy(&dir, KEEP_FOR);
    let Some(copied) = copied()? else { return Ok(None) };
    goods(copied, &dir)
}

/// 다 보낸 (또는 그만둔) 것이 [read]가 만든 임시 파일이면 지웁니다. 복사해 온 파일은 건드리지 않습니다.
pub fn forget(goods: &Goods) {
    forget_in(goods, &temp_dir());
}

/// 지난번에 만들어 두고 못 지운 임시 파일을 모두 지웁니다 (WirDrop이 켜질 때).
pub fn forget_all() {
    tidy(&temp_dir(), Duration::ZERO);
}

fn temp_dir() -> PathBuf {
    crate::paths::cache_dir().join("clipboard")
}

fn forget_in(goods: &Goods, dir: &Path) {
    for file in goods.files().iter().filter(|f| f.parent() == Some(dir)) {
        let _ = std::fs::remove_file(file);
    }
}

/// dir에서 만든 지 age가 넘은 파일을 지웁니다.
fn tidy(dir: &Path, age: Duration) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = entry
            .metadata()
            .is_ok_and(|m| m.is_file() && m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|e| e >= age)));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn available(format: u32) -> bool {
    // SAFETY: 꼴이 있는지만 묻습니다.
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// 클립보드를 열어 고른 꼴 하나를 베껴 옵니다.
fn copied() -> io::Result<Option<Copied>> {
    if !has_something() {
        return Ok(None);
    }
    open(HWND::default())?;
    let found = (|| {
        if let Some(files) = files().filter(|f| !f.is_empty()) {
            return Some(Copied::Files(files));
        }
        if let Some(text) = data(CF_UNICODETEXT).map(|b| text(&b)).filter(|t| !t.trim().is_empty()) {
            return Some(Copied::Text(text));
        }
        data(png_format())
            .filter(|b| b.starts_with(PNG_SIGNATURE))
            .map(Copied::Png)
            .or_else(|| data(CF_DIB).map(Copied::Dib))
    })();
    // SAFETY: 위에서 연 클립보드를 닫습니다. 가져온 것은 모두 베껴 두었습니다.
    let _ = unsafe { CloseClipboard() };
    Ok(found)
}

/// 열려 있는 클립보드의 파일 목록.
fn files() -> Option<Vec<PathBuf>> {
    if !available(CF_HDROP) {
        return None;
    }
    // SAFETY: 클립보드가 열린 동안만 핸들을 쓰고, 버퍼는 Windows가 알려 준 길이에 NUL 자리를 더합니다.
    unsafe {
        let drop = HDROP(GetClipboardData(CF_HDROP).ok()?.0);
        let count = DragQueryFileW(drop, u32::MAX, None);
        let file = |i| {
            let mut name = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
            let len = DragQueryFileW(drop, i, Some(&mut name)) as usize;
            (len > 0).then(|| PathBuf::from(String::from_utf16_lossy(&name[..len])))
        };
        Some((0..count).filter_map(file).collect())
    }
}

/// 열려 있는 클립보드에서 한 꼴의 바이트.
fn data(format: u32) -> Option<Vec<u8>> {
    if !available(format) {
        return None;
    }
    // SAFETY: 클립보드가 열린 동안 메모리를 잠그고, 그 크기만큼 베낀 뒤 풉니다.
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let at = GlobalLock(memory);
        if at.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(at.cast::<u8>(), GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }
}

/// CF_UNICODETEXT의 내용에서 첫 NUL까지.
fn text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|u| *u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// 클립보드에 있던 것을 보낼 것으로: 파일과 링크는 그대로, 글자와 그림은 dir에 파일로 만듭니다.
fn goods(copied: Copied, dir: &Path) -> io::Result<Option<Goods>> {
    let file = match copied {
        Copied::Files(files) => return Ok(Some(Goods::Files(files))),
        Copied::Text(text) => {
            if let Some(url) = link(&text) {
                return Ok(Some(Goods::Link(url)));
            }
            let path = new_file(dir, "txt")?;
            // iOS의 훑어보기는 BOM이 없으면 글자 집합을 짐작합니다.
            std::fs::write(&path, format!("\u{feff}{text}"))?;
            path
        }
        Copied::Png(bytes) => {
            let path = new_file(dir, "png")?;
            std::fs::write(&path, bytes)?;
            path
        }
        Copied::Dib(dib) => {
            let bmp = bmp(&dib).ok_or_else(|| io::Error::other("the picture on the clipboard is damaged"))?;
            let path = new_file(dir, "png")?;
            write_png(&bmp, &path).map_err(io::Error::other)?;
            path
        }
    };
    Ok(Some(Goods::Files(vec![file])))
}

/// 글자가 통째로 웹 주소 하나면 그 주소. 주소에 그대로 둘 수 없는 글자(한글 경로 같은)는 %로 적습니다:
/// iOS는 그런 글자가 든 주소를 열지 못할 수 있습니다.
fn link(text: &str) -> Option<String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://")?;
    let web = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    if !web || text.len() > MAX_LINK || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    if host.is_empty() {
        return None;
    }
    let mut url = format!("{}://{host}", scheme.to_ascii_lowercase());
    for c in path.chars() {
        if c.is_ascii() && !matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}') {
            url.push(c);
        } else {
            let mut utf8 = [0; 4];
            url.extend(c.encode_utf8(&mut utf8).bytes().map(|b| format!("%{b:02X}")));
        }
    }
    Some(url)
}

/// dir에 아직 없는, 지금 시각을 딴 이름. 받는 사람이 보는 이름입니다.
fn new_file(dir: &Path, ext: &str) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    // SAFETY: 시계를 읽기만 합니다.
    let t = unsafe { GetLocalTime() };
    let stem = format!(
        "{} {:04}-{:02}-{:02} {:02}.{:02}.{:02}",
        t!("클립보드", "Clipboard"),
        t.wYear,
        t.wMonth,
        t.wDay,
        t.wHour,
        t.wMinute,
        t.wSecond
    );
    Ok((1u32..)
        .map(|n| dir.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} {n}.{ext}") }))
        .find(|p| !p.exists())
        .expect("a free name"))
}

/// CF_DIB 앞에 BMP 파일의 머리(BITMAPFILEHEADER 14바이트)를 붙입니다. 픽셀이 시작하는 곳은 머리,
/// 색 마스크, 팔레트 다음입니다. 말이 안 되는 머리면 None.
fn bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let u32_at = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let header = u32_at(0)? as usize;
    if header < 40 {
        return None;
    }
    let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?);
    // BITMAPINFOHEADER만 마스크를 뒤에 따로 둡니다. V4와 V5는 머리 안에 있습니다.
    let masks = match (header, u32_at(16)?) {
        (40, 3) => 12, // BI_BITFIELDS
        (40, 6) => 16, // BI_ALPHABITFIELDS
        _ => 0,
    };
    let colours = match u32_at(32)? as usize {
        0 if bits <= 8 => 1usize << bits,
        n => n,
    };
    let pixels = colours.checked_mul(4)?.checked_add(header + masks)?;
    if pixels >= dib.len() {
        return None;
    }
    let mut file = Vec::with_capacity(14 + dib.len());
    file.extend_from_slice(b"BM");
    file.extend_from_slice(&u32::try_from(14 + dib.len()).ok()?.to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(&u32::try_from(14 + pixels).ok()?.to_le_bytes());
    file.extend_from_slice(dib);
    Some(file)
}

/// BMP 파일의 내용을 PNG로 적습니다.
fn write_png(bmp: &[u8], to: &Path) -> windows::core::Result<()> {
    com();
    // SAFETY: WIC의 스트림은 bmp를 빌려 읽고, bmp는 이 함수가 끝날 때까지 삽니다.
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let from = wic.CreateStream()?;
        from.InitializeFromMemory(bmp)?;
        let picture = wic
            .CreateDecoderFromStream(&from, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?
            .GetFrame(0)?;
        // 32비트 비트맵의 네 번째 바이트는 대개 쓰레기라 투명도로 읽지 않습니다.
        let opaque = wic.CreateFormatConverter()?;
        opaque.Initialize(
            &picture,
            &GUID_WICPixelFormat24bppBGR,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )?;
        let out = wic.CreateStream()?;
        out.InitializeFromFilename(&HSTRING::from(to.as_os_str()), GENERIC_WRITE.0)?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(windows::core::Error::empty)?;
        frame.Initialize(None)?;
        frame.WriteSource(&opaque, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{dib, dib_header, drop_list, put, utf16};
    use super::*;

    #[test]
    fn a_whole_web_address_is_a_link() {
        let is = |text: &str, url: &str| assert_eq!(link(text).as_deref(), Some(url));
        is("https://example.com/a?b=c#d", "https://example.com/a?b=c#d");
        is("  HTTP://example.com\r\n", "http://example.com");
        is("https://ko.wikipedia.org/wiki/한글", "https://ko.wikipedia.org/wiki/%ED%95%9C%EA%B8%80");
        is("https://example.com/%ED%95%9C?q={a|b}", "https://example.com/%ED%95%9C?q=%7Ba%7Cb%7D");
        for text in [
            "",
            "example.com",
            "https://",
            "https:///a",
            "ftp://example.com/a",
            "file:///C:/a.txt",
            "see https://example.com",
            "https://a.com\nhttps://b.com",
        ] {
            assert_eq!(link(text), None, "{text}");
        }
    }

    #[test]
    fn text_ends_at_the_first_nul() {
        let mut bytes = utf16("가나 a");
        bytes.extend_from_slice(&[b'x', 0, 1]);
        assert_eq!(text(&bytes), "가나 a");
        assert_eq!(text(&[]), "");
    }

    /// 머리(크기 header, 비트 수, 압축, 색 수) 뒤에 rest바이트가 있는 비트맵.
    fn a_dib(header: u32, bits: u16, compression: u32, colours: u32, rest: usize) -> Vec<u8> {
        let mut dib = vec![0u8; header as usize + rest];
        dib[..4].copy_from_slice(&header.to_le_bytes());
        dib[14..16].copy_from_slice(&bits.to_le_bytes());
        dib[16..20].copy_from_slice(&compression.to_le_bytes());
        dib[32..36].copy_from_slice(&colours.to_le_bytes());
        dib
    }

    #[test]
    fn a_bitmap_file_points_at_its_pixels() {
        let starts = |dib: &[u8]| bmp(dib).map(|f| u32::from_le_bytes(f[10..14].try_into().unwrap()));
        assert_eq!(starts(&a_dib(40, 24, 0, 0, 100)), Some(54));
        assert_eq!(starts(&a_dib(40, 32, 3, 0, 100)), Some(54 + 12), "masks after the header");
        assert_eq!(starts(&a_dib(124, 32, 3, 0, 100)), Some(14 + 124), "masks inside the header");
        assert_eq!(starts(&a_dib(40, 8, 0, 0, 2000)), Some(54 + 1024), "a full palette");
        assert_eq!(starts(&a_dib(40, 8, 0, 2, 2000)), Some(54 + 8), "a short palette");
        assert_eq!(starts(&a_dib(40, 8, 0, 0, 100)), None, "a palette longer than the data");
        assert_eq!(starts(&a_dib(40, 24, 0, u32::MAX, 100)), None);
        assert_eq!(starts(&a_dib(12, 24, 0, 0, 100)), None);
        assert_eq!(starts(&[40, 0, 0]), None);
        assert_eq!(&bmp(&a_dib(40, 24, 0, 0, 100)).unwrap()[..6], &[b'B', b'M', 154, 0, 0, 0]);
    }

    /// 3x2 그림: 24비트, 아래 줄부터.
    fn a_picture() -> Vec<u8> {
        let mut dib = dib_header(3, 2, 24).to_vec();
        dib.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0, 0]);
        dib.extend_from_slice(&[10, 20, 30, 40, 50, 60, 70, 80, 90, 0, 0, 0]);
        dib
    }

    #[test]
    fn text_and_pictures_become_files_and_go_away() {
        let work = tempfile::tempdir().unwrap();
        let dir = work.path().join("clipboard");
        let made = |copied| {
            let goods = goods(copied, &dir).unwrap().unwrap();
            let [file] = goods.files() else { panic!("{goods:?}") };
            (file.clone(), goods)
        };

        let (one, one_goods) = made(Copied::Text("안녕\r\nhello".into()));
        assert_eq!(std::fs::read_to_string(&one).unwrap(), "\u{feff}안녕\r\nhello");
        let (two, _) = made(Copied::Text("again".into()));
        assert_ne!(one, two);

        // PNG로 갔다가 돌아온 그림은 그대로입니다.
        let (png, _) = made(Copied::Dib(a_picture()));
        assert!(std::fs::read(&png).unwrap().starts_with(PNG_SIGNATURE));
        assert_eq!(dib(&png).unwrap(), a_picture());
        let bytes = std::fs::read(&png).unwrap();
        let (same, _) = made(Copied::Png(bytes.clone()));
        assert_eq!(std::fs::read(same).unwrap(), bytes);

        // 복사해 온 파일은 지우지 않습니다.
        let theirs = work.path().join("mine.txt");
        std::fs::write(&theirs, "x").unwrap();
        forget_in(&goods(Copied::Files(vec![theirs.clone()]), &dir).unwrap().unwrap(), &dir);
        assert!(theirs.is_file());
        forget_in(&one_goods, &dir);
        assert!(!one.exists() && two.exists());
        tidy(&dir, KEEP_FOR);
        assert!(two.exists());
        tidy(&dir, Duration::ZERO);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    }

    /// 진짜 클립보드로. 쓰는 사람의 클립보드를 건드리지 않게 따로 만든 창 스테이션(클립보드가 저마다
    /// 있습니다)에서 도는데, 프로세스가 통째로 옮겨 가므로 따로 돌립니다.
    #[test]
    #[ignore = "moves the whole process to its own window station: run it alone"]
    fn reads_what_was_copied() {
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
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
            .unwrap()
            .0 as isize
        };
        assert!(!has_something());
        assert_eq!(copied().unwrap(), None);

        let files = vec![PathBuf::from("C:\\a b.txt"), PathBuf::from("C:\\한글.png")];
        let text = (CF_UNICODETEXT, utf16("hello"));
        let picture = (CF_DIB, a_picture());
        put(owner, vec![text.clone(), (CF_HDROP, drop_list(&files))]).unwrap();
        assert_eq!(copied().unwrap(), Some(Copied::Files(files)));
        put(owner, vec![picture.clone(), text]).unwrap();
        assert_eq!(copied().unwrap(), Some(Copied::Text("hello".into())));
        put(owner, vec![(CF_UNICODETEXT, utf16(" \r\n")), picture]).unwrap();
        let Some(Copied::Dib(dib)) = copied().unwrap() else { panic!() };
        assert!(dib.starts_with(&a_picture()));
        let mut png = PNG_SIGNATURE.to_vec();
        png.push(7);
        put(owner, vec![(CF_DIB, a_picture()), (png_format(), png.clone())]).unwrap();
        let Some(Copied::Png(read)) = copied().unwrap() else { panic!() };
        assert!(read.starts_with(&png));
        put(owner, vec![(CF_UNICODETEXT, utf16(" "))]).unwrap();
        assert!(has_something());
        assert_eq!(copied().unwrap(), None);
    }
}
