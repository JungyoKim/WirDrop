//! 어느 권한으로 일하는지.
//!
//! 엔진은 SYSTEM 서비스로 돕니다: awdl0, usbfwd, 방화벽 규칙, Bluetooth 광고(ble.rs), 트레이의 파이프
//! 열기에 그 권한을 씁니다. 그 밖의 일(보낼 파일 읽기, 받은 파일 쓰기, 신원과 로그)은 모두 로그인한 사용자의 일이므로 사용자의 권한으로 합니다.
//! 그러지 않으면 서비스를 시작할 수 있는 누구나 SYSTEM의 손으로 아무 파일이나 읽고 쓸 수 있습니다.
//!
//! 서비스는 [act_for]로 사용자를 정하고, 엔진의 스레드들은 처음부터 끝까지 그 사용자로 돕니다
//! ([this_thread_as_user]). 권한이 필요한 몇 곳만 [elevated]로 그동안 되돌아옵니다. 반대로(필요한 곳만
//! 사용자로) 하지 않는 까닭: 빠뜨린 곳이 있으면 그 일이 실패할 뿐, 권한이 새지 않습니다.
//!
//! [act_for]를 부르지 않은 프로세스(트레이, UAC로 띄운 엔진, wirdrop-cli)에서는 아무것도 바꾸지 않습니다.
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{ERROR_NO_TOKEN, GetLastError, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows_sys::Win32::Security::{
    DuplicateTokenEx, GetLengthSid, GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSID, SecurityImpersonation, TOKEN_IMPERSONATE,
    TOKEN_QUERY, TOKEN_USER, TokenImpersonation, TokenUser, WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows_sys::Win32::System::RemoteDesktop::WTSQueryUserToken;
use windows_sys::Win32::System::Threading::{GetCurrentThread, OpenThreadToken, SetThreadToken};

/// 엔진이 맡은 사용자.
struct User {
    /// 스레드에 거는 (impersonation) 토큰.
    token: OwnedHandle,
    sid: Vec<u8>,
}

static USER: OnceLock<User> = OnceLock::new();

impl User {
    /// 프로세스 토큰(primary)이든 스레드 토큰이든, token의 사용자.
    fn of(token: &OwnedHandle) -> io::Result<User> {
        let sid = sid_of(token)?;
        let mut copy: HANDLE = null_mut();
        // SAFETY: 살아 있는 토큰을 복제하고, 받은 핸들은 OwnedHandle이 닫습니다.
        let token = unsafe {
            let access = TOKEN_QUERY | TOKEN_IMPERSONATE;
            check(DuplicateTokenEx(
                token.as_raw_handle(),
                access,
                null(),
                SecurityImpersonation,
                TokenImpersonation,
                &mut copy,
            ))?;
            OwnedHandle::from_raw_handle(copy)
        };
        Ok(User { token, sid })
    }
}

/// 이제부터 session에 로그인한 사용자의 일을 합니다. SYSTEM만 할 수 있고, 한 번만 정해집니다. 그 뒤로
/// 스레드를 사용자로 돌리는 것은 부르는 쪽입니다 ([this_thread_as_user], [as_user]).
pub fn act_for(session: u32) -> io::Result<()> {
    let mut token: HANDLE = null_mut();
    // SAFETY: 받은 토큰은 OwnedHandle이 닫습니다.
    let token = unsafe {
        check(WTSQueryUserToken(session, &mut token))?;
        OwnedHandle::from_raw_handle(token)
    };
    let user = User::of(&token)?;
    USER.set(user).map_err(|_| io::Error::other("the user is already set"))
}

/// 이 스레드를 끝까지 사용자로 돌립니다: 런타임이 스레드를 시작할 때마다.
pub fn this_thread_as_user() {
    if let Some(user) = USER.get() {
        set_thread_token(user.token.as_raw_handle());
    }
}

/// f를 사용자로 합니다: 엔진의 런타임이 아닌 스레드에서 사용자의 파일을 만질 때.
pub fn as_user<T>(f: impl FnOnce() -> T) -> T {
    let Some(user) = USER.get() else { return f() };
    let _back = Switched::to(user.token.as_raw_handle());
    f()
}

/// f를 서비스의 권한(SYSTEM)으로 합니다: awdl0, usbfwd, 방화벽 규칙, BLE 광고. 사용자나 상대가 정한
/// 경로를 여기서 열지 마세요.
pub fn elevated<T>(f: impl FnOnce() -> T) -> T {
    if USER.get().is_none() {
        return f();
    }
    let _back = Switched::to(null_mut());
    f()
}

/// 사용자가 (또는 이미 관리자인 누군가가) 만든 커널 개체입니다. 엔진이 접속한 파이프를 정말 그
/// 사용자의 트레이가 열었는지 봅니다: 이름이 정해져 있어 다른 사용자가 먼저 열어 둘 수 있습니다.
pub fn made_by_user(object: &impl AsRawHandle) -> io::Result<bool> {
    match USER.get() {
        Some(user) => Ok(trusted(&owner_of(object)?, &user.sid)),
        None => Ok(true),
    }
}

/// owner의 것을 user의 것으로 믿어도 되는지. 관리자 권한으로 띄운 트레이가 만든 것은 관리자 그룹의
/// 것입니다.
fn trusted(owner: &[u8], user: &[u8]) -> bool {
    // SAFETY: owner는 sid_at이 통째로 복사한 SID입니다.
    let known = |kind| unsafe { IsWellKnownSid(owner.as_ptr() as _, kind) } != 0;
    owner == user || known(WinBuiltinAdministratorsSid) || known(WinLocalSystemSid)
}

fn owner_of(object: &impl AsRawHandle) -> io::Result<Vec<u8>> {
    let (mut owner, mut descriptor) = (null_mut(), null_mut());
    // SAFETY: owner는 descriptor 안을 가리키고, descriptor는 복사한 뒤 한 번 놓습니다.
    unsafe {
        let e = GetSecurityInfo(
            object.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        if e != 0 {
            return Err(io::Error::from_raw_os_error(e as i32));
        }
        let sid = sid_at(owner);
        LocalFree(descriptor);
        Ok(sid)
    }
}

/// SID를 통째로 복사합니다.
///
/// # Safety
/// sid는 살아 있는 올바른 SID여야 합니다.
unsafe fn sid_at(sid: PSID) -> Vec<u8> {
    // SAFETY: 위의 약속대로 GetLengthSid만큼 읽을 수 있습니다.
    unsafe { std::slice::from_raw_parts(sid.cast::<u8>(), GetLengthSid(sid) as usize) }.to_vec()
}

/// 스레드의 토큰을 바꿔 두고, 버리면 앞의 것으로 되돌립니다.
struct Switched {
    previous: Option<OwnedHandle>,
}

impl Switched {
    fn to(token: HANDLE) -> Switched {
        let previous = thread_token();
        set_thread_token(token);
        Switched { previous }
    }
}

impl Drop for Switched {
    fn drop(&mut self) {
        set_thread_token(self.previous.as_ref().map_or(null_mut(), |t| t.as_raw_handle()));
    }
}

/// 지금 스레드에 걸린 토큰. 없으면 (프로세스의 권한으로 돌고 있으면) None.
fn thread_token() -> Option<OwnedHandle> {
    let mut token: HANDLE = null_mut();
    // SAFETY: 받은 핸들은 OwnedHandle이 닫습니다. 토큰을 여는 것은 프로세스의 권한으로 합니다.
    unsafe {
        if OpenThreadToken(GetCurrentThread(), TOKEN_QUERY | TOKEN_IMPERSONATE, 1, &mut token) != 0 {
            return Some(OwnedHandle::from_raw_handle(token));
        }
        match GetLastError() {
            ERROR_NO_TOKEN => None,
            e => stop("reading the thread's token", e),
        }
    }
}

/// 스레드를 token으로 돌립니다. null이면 프로세스의 권한으로.
fn set_thread_token(token: HANDLE) {
    // SAFETY: 살아 있는 토큰이나 null을 지금 스레드에 겁니다.
    unsafe {
        if SetThreadToken(null(), token) == 0 {
            stop("setting the thread's token", GetLastError());
        }
    }
}

/// 어느 권한인지 모르는 채로 이어 가지 않습니다.
fn stop(what: &str, error: u32) -> ! {
    tracing::error!("{what} failed ({}): stopping", io::Error::from_raw_os_error(error as i32));
    std::process::abort()
}

fn sid_of(token: &OwnedHandle) -> io::Result<Vec<u8>> {
    // TOKEN_USER와 그 뒤의 SID (많아야 68바이트), 포인터에 맞게 정렬.
    let mut buf = [0u64; 32];
    let mut len = 0;
    // SAFETY: 버퍼의 크기를 주고, 채워진 SID를 그 길이만큼 복사합니다.
    unsafe {
        check(GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buf.as_mut_ptr().cast(),
            size_of_val(&buf) as u32,
            &mut len,
        ))?;
        Ok(sid_at((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid))
    }
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Security::TOKEN_DUPLICATE;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    fn this_user() -> User {
        let mut token: HANDLE = null_mut();
        // SAFETY: 받은 핸들은 OwnedHandle이 닫습니다.
        let token = unsafe {
            assert_ne!(OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut token), 0);
            OwnedHandle::from_raw_handle(token)
        };
        User::of(&token).unwrap()
    }

    /// 서비스 대신 이 프로세스의 사용자로: 토큰이 걸리고 풀리는 순서는 같습니다.
    #[test]
    fn threads_switch_and_come_back() {
        let impersonating = || thread_token().is_some();
        assert!(!impersonating());
        as_user(|| assert!(!impersonating(), "no user is set yet"));
        assert!(USER.set(this_user()).is_ok());

        // 평범한 스레드는 서비스의 권한으로 시작하고, 사용자의 일만 사용자로 합니다.
        as_user(|| {
            assert!(impersonating());
            elevated(|| {
                assert!(!impersonating());
                as_user(|| assert!(impersonating()));
                assert!(!impersonating());
            });
            assert!(impersonating());
            // 새 스레드는 이어받지 않습니다.
            std::thread::spawn(move || assert!(thread_token().is_none())).join().unwrap();
        });
        assert!(!impersonating());

        // 패닉해도 되돌아옵니다.
        let _ = std::panic::catch_unwind(|| as_user(|| panic!("expected")));
        assert!(!impersonating());

        // 엔진의 런타임: 모든 스레드가, 블로킹 스레드도, 사용자로 돕니다.
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .on_thread_start(this_thread_as_user)
            .build()
            .unwrap();
        rt.block_on(async {
            assert!(tokio::spawn(async { thread_token().is_some() }).await.unwrap());
            assert!(tokio::task::spawn_blocking(|| thread_token().is_some()).await.unwrap());
            assert!(tokio::task::spawn_blocking(|| elevated(|| thread_token().is_none())).await.unwrap());
            assert!(tokio::task::spawn_blocking(|| thread_token().is_some()).await.unwrap());
        });

        // 이 프로세스가 연 파이프는 이 사용자의 것입니다.
        let rt = tokio::runtime::Builder::new_current_thread().enable_io().build().unwrap();
        rt.block_on(async {
            use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};
            let name = format!(r"\\.\pipe\wirdrop-rights-{}", std::process::id());
            let _server = ServerOptions::new().create(&name).unwrap();
            let client = ClientOptions::new().open(&name).unwrap();
            assert!(made_by_user(&client).unwrap());
        });
    }
    #[test]
    fn only_the_user_and_administrators_are_trusted() {
        // S-1-5-<parts>
        let sid = |parts: &[u32]| {
            let mut sid = vec![1, parts.len() as u8, 0, 0, 0, 0, 0, 5];
            sid.extend(parts.iter().flat_map(|p| p.to_le_bytes()));
            sid
        };
        let (user, other) = (sid(&[21, 1, 2, 3, 1001]), sid(&[21, 1, 2, 3, 1002]));
        assert!(trusted(&user, &user));
        assert!(!trusted(&other, &user), "someone else on this PC");
        assert!(!trusted(&sid(&[32, 545]), &user), "the Users group");
        assert!(trusted(&sid(&[32, 544]), &user), "Administrators");
        assert!(trusted(&sid(&[18]), &user), "SYSTEM");
    }
}
