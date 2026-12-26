//! Windows App Runtime 2: 메뉴와 기기 목록(crates/menu의 WinUI)이 쓰는 Microsoft의 구성 요소입니다.
//! Windows의 앱들이 업데이트하며 함께 들이므로 대개 있지만, 없는 PC에서는 기기 목록을 열 수 없습니다.
//! 그때 사용자가 청하면 Microsoft에서 받아, 우리가 아는 그 파일인지 확인하고 설치합니다.
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// 받을 설치 파일(2.7.2, x64)과 그 크기, SHA-256. 설치한 뒤의 새 버전은 Windows가 들입니다.
const SETUP: &str = "https://aka.ms/windowsappsdk/2.7/2.7.2/windowsappruntimeinstall-x64.exe";
pub const SETUP_SIZE: u64 = 125_485_368;
const SETUP_SHA256: &str = "868f590fb7c3d714f00de4131b2c2b7108147fe3f52e4c6cb00a343918305f4f";
/// 사용자가 직접 받을 수 있는 Microsoft의 페이지.
pub const PAGE: &str = "https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads";

#[derive(Debug)]
pub enum Failed {
    /// 사용자가 멈췄습니다.
    Stopped,
    Download(io::Error),
    /// 설치 파일이 이 코드로 끝났고 런타임은 여전히 없습니다.
    Setup(u32),
}

/// 받아서 설치합니다. 받는 동안 받은 바이트를 on에 알립니다 (다 받으면 [SETUP_SIZE]이고 그때부터는
/// 설치 중입니다). stop이 켜지면 받기를 멈춥니다.
pub fn install(stop: &AtomicBool, on: &mut dyn FnMut(u64)) -> Result<(), Failed> {
    let dir = tempfile::Builder::new().prefix("WirDrop-runtime-").tempdir().map_err(Failed::Download)?;
    let setup = dir.path().join("WindowsAppRuntimeInstall-x64.exe");
    fetch(&setup, stop, on).map_err(|e| if stop.load(Relaxed) { Failed::Stopped } else { Failed::Download(e) })?;
    if stop.load(Relaxed) {
        return Err(Failed::Stopped);
    }
    let done = crate::win::hidden(&setup.to_string_lossy())
        .arg("--quiet")
        .status()
        .map_err(Failed::Download)?;
    let code = done.code().unwrap_or(-1) as u32;
    let there = wirdrop_menu::runtime_installed();
    tracing::info!("the Windows App Runtime's setup ended with {code:#x}; installed: {there}");
    // 코드가 아니라 결과를 봅니다: 이미 더 새 것이 있는 부속 하나 때문에도 실패라고 합니다.
    if there { Ok(()) } else { Err(Failed::Setup(code)) }
}

fn fetch(to: &Path, stop: &AtomicBool, on: &mut dyn FnMut(u64)) -> io::Result<()> {
    let mut out = Watched {
        out: io::BufWriter::new(std::fs::File::create(to)?),
        digest: ring::digest::Context::new(&ring::digest::SHA256),
        done: 0,
        stop,
        on,
    };
    crate::update::get(SETUP, SETUP_SIZE, &mut out)?;
    out.flush()?;
    out.check(SETUP_SIZE, SETUP_SHA256)
}

/// 지나가는 내용을 해시하고 세며 씁니다. 멈추라고 하면 오류를 냅니다.
struct Watched<'a, W: Write> {
    out: W,
    digest: ring::digest::Context,
    done: u64,
    stop: &'a AtomicBool,
    on: &'a mut dyn FnMut(u64),
}

impl<W: Write> Watched<'_, W> {
    fn check(self, size: u64, sha256: &str) -> io::Result<()> {
        let digest = crate::update::hex(self.digest.finish().as_ref());
        if self.done == size && digest == sha256 {
            Ok(())
        } else {
            Err(io::Error::other(format!("not the file expected ({} bytes, {digest})", self.done)))
        }
    }
}

impl<W: Write> Write for Watched<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.stop.load(Relaxed) {
            return Err(io::Error::other("stopped"));
        }
        let n = self.out.write(buf)?;
        self.digest.update(&buf[..n]);
        self.done += n as u64;
        (self.on)(self.done);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watched<'a>(stop: &'a AtomicBool, on: &'a mut dyn FnMut(u64)) -> Watched<'a, Vec<u8>> {
        Watched {
            out: Vec::new(),
            digest: ring::digest::Context::new(&ring::digest::SHA256),
            done: 0,
            stop,
            on,
        }
    }

    #[test]
    fn only_the_known_file_passes_and_a_stop_ends_the_download() {
        const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let stop = AtomicBool::new(false);
        let mut seen = Vec::new();
        let mut on = |done| seen.push(done);
        let mut w = watched(&stop, &mut on);
        w.write_all(b"ab").unwrap();
        w.write_all(b"c").unwrap();
        assert!(w.check(3, ABC).is_ok());
        assert_eq!(seen, [2, 3]);

        let mut on = |_| {};
        let mut w = watched(&stop, &mut on);
        w.write_all(b"abd").unwrap();
        assert!(w.check(3, ABC).is_err());

        let mut on = |_| {};
        let mut w = watched(&stop, &mut on);
        w.write_all(b"ab").unwrap();
        stop.store(true, Relaxed);
        assert!(w.write_all(b"c").is_err());
    }

    /// 런타임이 없는 PC에서 실제로 받아 설치하고 메뉴를 띄웁니다. 다시 지우지 않습니다.
    ///
    ///     cargo test -p wirdrop-app -- --ignored --exact --nocapture runtime::tests::a_pc_without_it_gets_menus
    #[test]
    #[ignore = "downloads 125 MB and installs the Windows App Runtime on this PC"]
    fn a_pc_without_it_gets_menus() {
        assert!(!wirdrop_menu::runtime_installed(), "it's here already: nothing to try");
        assert!(wirdrop_menu::Menu::start(|_| {}).is_err());
        let mut last = 0;
        install(&AtomicBool::new(false), &mut |done| last = done).unwrap();
        assert_eq!(last, SETUP_SIZE);
        // 같은 프로세스에서 바로 됩니다: WirDrop을 다시 켤 필요가 없습니다.
        assert!(wirdrop_menu::Menu::start(|_| {}).is_ok());
    }
}
