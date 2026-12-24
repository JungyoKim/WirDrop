//! 관리자 권한이 필요한 일과, Windows 로그인 때 시작하기.
//!
//! 엔진(Wintun의 awdl0, 방화벽 규칙)은 관리자 권한으로 돕니다. 보통은 설치 때 만든 WirDropEngine
//! 서비스로 띄우고, 서비스가 없으면 트레이 앱이 UAC로 띄워 트레이 앱이 끝날 때까지 둡니다.
//! WirDrop은 세션 사이에 관리자 권한을 쥐고 있지 않습니다 (가장 높은 권한의 예약 작업 같은 것):
//! 서명 없는 프로그램이 그러면 Defender가 악성 지속 장치로 보는 것이 옳습니다.
//!
//! 탐색기 메뉴는 서명 없는 스파스 패키지 WirDrop.ContextMenu.msix입니다. 관리자가 -AllowUnsigned로
//! 등록하면 Windows가 받아 주므로 (COM 서버가 실행 파일 활성화라서) 인증서를 만들거나 신뢰하거나
//! 어디에 두지 않습니다.
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Security::{
    DuplicateTokenEx, GetTokenInformation, SecurityImpersonation, TOKEN_ADJUST_DEFAULT, TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY,
    TOKEN_DUPLICATE, TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TokenElevation, TokenElevationType, TokenElevationTypeFull, TokenPrimary,
};
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::System::Threading::{
    CREATE_PROCESS_LOGON_FLAGS, CREATE_UNICODE_ENVIRONMENT, CreateProcessWithTokenW, GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcess,
    OpenProcessToken, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, STARTUPINFOW, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId, SW_HIDE};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::win::hidden;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const PACKAGE: &str = "WirDrop.ContextMenu";
pub const MSIX: &str = "WirDrop.ContextMenu.msix";
/// 사용자가 UAC 창에서 거절했습니다.
pub const ERROR_CANCELLED: i32 = 1223;

/// WirDrop.exe를 args와 함께 UAC로 실행합니다. wait면 끝날 때까지 기다려 종료 코드를 돌려줍니다.
/// 사용자가 거절하면 ERROR_CANCELLED로 실패합니다.
pub fn run_elevated(args: &str, wait: bool) -> io::Result<u32> {
    let exe = HSTRING::from(crate::paths::exe().as_os_str());
    let params = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: info와 그 문자열은 호출보다 오래 살고, 프로세스 핸들은 아래에서 닫습니다.
    unsafe {
        ShellExecuteExW(&mut info).map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xffff))?;
        let mut code = 0;
        if wait && !info.hProcess.is_invalid() && WaitForSingleObject(info.hProcess, INFINITE) == WAIT_OBJECT_0 {
            let _ = GetExitCodeProcess(info.hProcess, &mut code);
        }
        if !info.hProcess.is_invalid() {
            let _ = CloseHandle(info.hProcess);
        }
        Ok(code)
    }
}

/// 이 프로세스가 UAC로 관리자 권한을 얻어 돌고 있으면, 같은 인자로 탐색기와 같은 (일반) 권한의
/// WirDrop을 띄우고 true. 그러면 이 프로세스는 할 일이 없습니다.
///
/// 관리자 권한의 트레이는 제 일을 못 합니다: 일반 권한인 탐색기 메뉴가 그 파이프를 열지 못해 AirDrop을
/// 눌러도 아무 일도 없고, 받은 파일도 관리자 권한의 앱으로 열게 됩니다.
pub fn run_as_shell_user(args: &[String]) -> io::Result<bool> {
    match shell_token()? {
        Some(token) => spawn_as(&token, args).map(|()| true),
        None => Ok(false),
    }
}

/// 우리가 UAC로 권한을 얻었고 셸(탐색기)은 그렇지 않으면 셸의 토큰. UAC를 끈 PC나 기본 Administrator
/// 계정에서는 모두 같은 권한이라 None입니다.
fn shell_token() -> io::Result<Option<OwnedHandle>> {
    // SAFETY: 받은 핸들은 모두 OwnedHandle이 닫습니다.
    unsafe {
        let mut own = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut own)?;
        let own = OwnedHandle::from_raw_handle(own.0);
        if token_number(&own, TokenElevationType)? != TokenElevationTypeFull.0 as u32 {
            return Ok(None);
        }
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        if pid == 0 {
            return Ok(None);
        }
        let shell = OwnedHandle::from_raw_handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?.0);
        let mut token = HANDLE::default();
        OpenProcessToken(HANDLE(shell.as_raw_handle()), TOKEN_QUERY | TOKEN_DUPLICATE, &mut token)?;
        let token = OwnedHandle::from_raw_handle(token.0);
        // 셸도 관리자 권한이면 다시 띄워도 마찬가지입니다 (끝없이 되풀이하게 됩니다).
        if token_number(&token, TokenElevation)? != 0 {
            return Ok(None);
        }
        let mut primary = HANDLE::default();
        DuplicateTokenEx(
            HANDLE(token.as_raw_handle()),
            TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID,
            None,
            SecurityImpersonation,
            TokenPrimary,
            &mut primary,
        )?;
        Ok(Some(OwnedHandle::from_raw_handle(primary.0)))
    }
}

/// 토큰의 숫자 하나짜리 정보.
fn token_number(token: &OwnedHandle, what: TOKEN_INFORMATION_CLASS) -> io::Result<u32> {
    let (mut value, mut len) = (0u32, 0);
    // SAFETY: 크기를 준 4바이트 출력 값.
    unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            what,
            Some((&raw mut value).cast()),
            size_of::<u32>() as u32,
            &mut len,
        )?
    };
    Ok(value)
}

/// Windows 프로그램이 다시 나눠 읽을 명령줄. 경로에는 따옴표가 없지만 역슬래시로 끝날 수는 있고("C:\"),
/// 그러면 닫는 따옴표가 글자가 되므로 두 번 씁니다.
fn command_line(exe: &str, args: &[String]) -> String {
    let quoted = |s: &str| format!("\"{s}{}\"", "\\".repeat(s.len() - s.trim_end_matches('\\').len()));
    std::iter::once(exe)
        .chain(args.iter().map(String::as_str))
        .map(quoted)
        .collect::<Vec<_>>()
        .join(" ")
}

/// 이 WirDrop.exe를 token의 사용자로, 그 사용자의 환경 변수와 함께 띄웁니다.
fn spawn_as(token: &OwnedHandle, args: &[String]) -> io::Result<()> {
    let exe = HSTRING::from(crate::paths::exe().as_os_str());
    let mut command: Vec<u16> = command_line(&exe.to_string_lossy(), args).encode_utf16().chain(Some(0)).collect();
    let token = HANDLE(token.as_raw_handle());
    // SAFETY: 문자열과 환경 블록은 호출보다 오래 살고, 받은 핸들과 블록은 한 번씩 놓습니다.
    unsafe {
        let mut env = std::ptr::null_mut();
        CreateEnvironmentBlock(&mut env, Some(token), false)?;
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut started = PROCESS_INFORMATION::default();
        let result = CreateProcessWithTokenW(
            token,
            CREATE_PROCESS_LOGON_FLAGS(0),
            &exe,
            Some(PWSTR(command.as_mut_ptr())),
            CREATE_UNICODE_ENVIRONMENT,
            Some(env),
            PCWSTR::null(),
            &startup,
            &mut started,
        );
        let _ = DestroyEnvironmentBlock(env);
        result?;
        let _ = CloseHandle(started.hProcess);
        let _ = CloseHandle(started.hThread);
    }
    Ok(())
}

/// 엔진을 관리자 권한으로 띄웁니다. 사용자가 창에 답하면 돌아옵니다.
pub fn start_engine() -> io::Result<()> {
    // 서비스를 설정하는 데 UAC 창이 한 번(보통 설치 프로그램의 것) 필요하고, 아직 WinUSB가 아닌
    // 어댑터(처음 꽂은 것)도 한 번 필요합니다. 그 뒤로는 없습니다.
    let mut setup = Vec::new();
    if !crate::service::current() {
        setup.push("--service on");
    }
    if crate::driver::needs_binding() {
        setup.push("--driver on");
    }
    if !setup.is_empty() {
        match run_elevated(&format!("--setup {}", setup.join(" ")), true)? {
            0 => {}
            code => {
                return Err(io::Error::other(tf!(
                    "서비스 설치가 {code} 코드로 끝났습니다 (setup.log)",
                    "Service setup ended with code {code} (setup.log)"
                )));
            }
        }
    }
    crate::service::start(crate::ipc::current_session()).or_else(|e| {
        tracing::warn!("can't start the service, so the engine directly: {e}");
        run_elevated("--engine", false).map(drop)
    })
}

/// "2357:0138" (제조사:제품, 16진수).
fn usb_id(text: &str) -> Option<(u16, u16)> {
    let (vid, pid) = text.split_once(':')?;
    Some((u16::from_str_radix(vid, 16).ok()?, u16::from_str_radix(pid, 16).ok()?))
}

/// WirDrop.exe --setup [--menu on|off] [--service on|off] [--driver on|off|probe [--adapter VID:PID]]을 관리자
/// 권한으로: 탐색기 메뉴, 엔진 서비스, WinUSB 위의 어댑터 (driver.rs).
pub fn setup_main(args: &[String]) -> io::Result<()> {
    crate::paths::init_log("setup");
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str);
    let (menu, service, driver) = (value("--menu"), value("--service"), value("--driver"));
    let adapter = value("--adapter").and_then(usb_id);
    // 앞의 것이 어찌 되었든 요청한 부분을 모두 합니다 (설치는 셋을 한꺼번에 요청합니다). 결과는 첫
    // 실패입니다.
    let results = [
        match service {
            Some("on") => crate::service::install(),
            Some("off") => crate::service::remove(),
            _ => Ok(()),
        },
        match driver {
            // 못 읽는 --adapter를 모든 어댑터로 여기지 않습니다.
            Some(_) if value("--adapter").is_some() && adapter.is_none() => Err(io::Error::other("--adapter wants VID:PID, like 2357:0138")),
            Some("on") => crate::driver::bind(adapter).map(drop),
            Some("off") => crate::driver::unbind(adapter).map(drop),
            Some("probe") => crate::driver::probe(adapter),
            _ => Ok(()),
        },
        match menu {
            Some("on") => install_menu(),
            Some("off") => remove_menu(),
            _ => Ok(()),
        },
    ];
    for e in results.iter().filter_map(|r| r.as_ref().err()) {
        tracing::error!("setup: {e}");
    }
    let result = results.into_iter().find(Result::is_err).unwrap_or(Ok(()));
    if result.is_ok() {
        tracing::info!("setup done (menu: {menu:?}, service: {service:?}, driver: {driver:?})");
    }
    result
}

fn powershell(script: &str) -> io::Result<()> {
    let out = hidden("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_string()))
    }
}

fn ps_quote(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', "''"))
}

fn install_dir() -> PathBuf {
    crate::paths::exe().parent().map(Path::to_path_buf).unwrap_or_default()
}

/// Windows 11 탐색기 메뉴에 AirDrop을 넣는 스파스 패키지를 관리자 권한으로 등록합니다. 이 폴더의
/// WirDrop.exe와 wirdrop_shell.dll을 가리키므로 폴더가 옮겨지면 다시 등록해야 합니다.
pub fn install_menu() -> io::Result<()> {
    let dir = install_dir();
    let msix = dir.join(MSIX);
    if !msix.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("{} is missing", msix.display())));
    }
    let script = format!(
        "$ErrorActionPreference='Stop'; \
         Get-AppxPackage -Name {PACKAGE} | Remove-AppxPackage; \
         Add-AppxPackage -Path {} -ExternalLocation {} -AllowUnsigned -ForceApplicationShutdown",
        ps_quote(&msix),
        ps_quote(&dir)
    );
    powershell(&script)?;
    tracing::info!("Explorer menu package registered from {}", dir.display());
    Ok(())
}

pub fn remove_menu() -> io::Result<()> {
    powershell(&format!("Get-AppxPackage -Name {PACKAGE} | Remove-AppxPackage"))
}

/// 메뉴 패키지가 이 사용자에게 등록되어 있습니다.
pub fn menu_installed() -> bool {
    registered_menu().is_some()
}

/// 등록된 메뉴 패키지가 WirDrop.exe 옆의 것과 버전이 다릅니다: 업데이트가 등록 내용(AirDrop이 뜨는
/// 항목)을 바꿨으니 다시 등록해야 합니다. Windows는 등록할 때의 매니페스트를 그대로 둡니다.
pub fn menu_outdated() -> bool {
    let Some(registered) = registered_menu() else { return false };
    let manifest = std::fs::read_to_string(install_dir().join(r"package\AppxManifest.xml")).unwrap_or_default();
    let staged = manifest
        .split("<Identity")
        .nth(1)
        .and_then(|s| s.split("Version=\"").nth(1))
        .and_then(|s| s.split('"').next());
    // 등록된 것의 전체 이름: Name_Version_Architecture__PublisherId.
    staged.is_some_and(|v| registered.split('_').nth(1) != Some(v))
}

/// 이 사용자에게 등록된 메뉴 패키지의 전체 이름.
fn registered_menu() -> Option<String> {
    const REPO: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    let key = windows_registry::CURRENT_USER.open(REPO).ok()?;
    let mut keys = key.keys().ok()?;
    keys.find(|k| k.starts_with(&format!("{PACKAGE}_")))
}

pub fn autostart() -> bool {
    windows_registry::CURRENT_USER
        .open(RUN_KEY)
        .and_then(|k| k.get_string("WirDrop"))
        .is_ok_and(|cmd| {
            cmd.to_ascii_lowercase()
                .contains(&crate::paths::exe().display().to_string().to_ascii_lowercase())
        })
}

pub fn set_autostart(on: bool) -> io::Result<()> {
    let key = windows_registry::CURRENT_USER.create(RUN_KEY)?;
    if on {
        key.set_string("WirDrop", format!("\"{}\" --autostart", crate::paths::exe().display()))?;
    } else {
        let _ = key.remove_value("WirDrop");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn usb_ids_read_as_hex() {
        assert_eq!(super::usb_id("2357:0138"), Some((0x2357, 0x0138)));
        assert_eq!(super::usb_id("2357"), None);
        assert_eq!(super::usb_id("2357:xyz"), None);
    }

    #[test]
    fn arguments_survive_the_command_line() {
        let args = ["--pick", r"D:\a b\c.jpg", r"C:\"].map(String::from);
        let line = super::command_line(r"C:\Program Files\WirDrop\WirDrop.exe", &args);
        assert_eq!(line, r#""C:\Program Files\WirDrop\WirDrop.exe" "--pick" "D:\a b\c.jpg" "C:\\""#);
    }
}
