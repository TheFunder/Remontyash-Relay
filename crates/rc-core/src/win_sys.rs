use std::sync::atomic::{AtomicBool, Ordering};

use crate::{APP_DISPLAY_NAME, MIXED_PROXY_PORT};

static PROXY_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Panic-safe & exit-safe rollback for Windows System Proxy settings.
pub fn emergency_cleanup() {
    if PROXY_ACTIVE.swap(false, Ordering::SeqCst) {
        let _ = disable_system_proxy();
    }
}

/// Clears stale `ProxyEnable` on cold start if it points to our local proxy port (`127.0.0.1:17890`),
/// protecting users whose previous session ended due to OS reboot or BSOD.
pub fn cleanup_stale_proxy_on_startup() {
    #[cfg(windows)]
    {
        if let Some((enabled, server)) = imp::read_system_proxy() {
            let expected = format!("127.0.0.1:{MIXED_PROXY_PORT}");
            if enabled && server.contains(&expected) {
                let _ = imp::disable_system_proxy();
            }
        }
    }
}

pub fn enable_system_proxy() -> Result<(), String> {
    #[cfg(windows)]
    {
        let addr = format!("127.0.0.1:{MIXED_PROXY_PORT}");
        imp::enable_system_proxy(&addr)?;
        PROXY_ACTIVE.store(true, Ordering::SeqCst);
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

pub fn disable_system_proxy() -> Result<(), String> {
    #[cfg(windows)]
    {
        let res = imp::disable_system_proxy();
        PROXY_ACTIVE.store(false, Ordering::SeqCst);
        res
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        imp::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn relaunch_elevated() -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::relaunch_elevated()
    }
    #[cfg(not(windows))]
    {
        Err("Доступно только в Windows".to_string())
    }
}

/// Acquires the named single-instance Mutex.
/// If another instance is already running, focuses its main window (`APP_DISPLAY_NAME`) and returns `None`.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    #[cfg(windows)]
    {
        imp::acquire_single_instance(APP_DISPLAY_NAME)
    }
    #[cfg(not(windows))]
    {
        Some(SingleInstanceGuard { _raw: 0 })
    }
}

/// Restores and brings the main window to foreground (e.g. from system tray).
pub fn show_main_window() {
    #[cfg(windows)]
    {
        imp::focus_window_by_title(APP_DISPLAY_NAME);
    }
}

/// Requests Windows 11 native DWM rounded corners (`DWMWCP_ROUND = 2`) for the undecorated main window.
pub fn apply_window_rounding() {
    #[cfg(windows)]
    {
        imp::apply_window_rounding(APP_DISPLAY_NAME);
    }
}

/// Opens a directory in Windows Explorer.
pub fn open_folder(path: &std::path::Path) {
    #[cfg(windows)]
    {
        imp::open_folder(path);
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

pub struct SingleInstanceGuard {
    _raw: usize,
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if self._raw != 0 {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(
                    self._raw as windows_sys::Win32::Foundation::HANDLE,
                );
            }
        }
    }
}

/// Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) ensuring all child processes
/// (`citrus.exe`, `winws2.exe`) terminate immediately when the app exits or crashes.
pub struct ProcessJob {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

unsafe impl Send for ProcessJob {}
unsafe impl Sync for ProcessJob {}

impl ProcessJob {
    pub fn new() -> Result<Self, String> {
        #[cfg(windows)]
        {
            imp::create_kill_on_close_job().map(|handle| Self { handle })
        }
        #[cfg(not(windows))]
        {
            Ok(Self {})
        }
    }

    pub fn assign(&self, child: &std::process::Child) -> Result<(), String> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            imp::assign_to_job(
                self.handle,
                child.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE,
            )
        }
        #[cfg(not(windows))]
        {
            let _ = child;
            Ok(())
        }
    }
}

#[cfg(windows)]
impl Drop for ProcessJob {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;
    use std::iter::once;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SZ, RegCloseKey,
        RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };

    use super::SingleInstanceGuard;

    const INTERNET_SETTINGS_KEY: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings";
    const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;
    const INTERNET_OPTION_REFRESH: u32 = 37;

    #[link(name = "wininet")]
    extern "system" {
        fn InternetSetOptionW(
            hinternet: *mut core::ffi::c_void,
            dwoption: u32,
            lpbuffer: *mut core::ffi::c_void,
            dwbufferlength: u32,
        ) -> i32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *const core::ffi::c_void,
            cbattribute: u32,
        ) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(once(0)).collect()
    }

    fn notify_wininet() {
        unsafe {
            InternetSetOptionW(null_mut(), INTERNET_OPTION_SETTINGS_CHANGED, null_mut(), 0);
            InternetSetOptionW(null_mut(), INTERNET_OPTION_REFRESH, null_mut(), 0);
        }
    }

    pub fn read_system_proxy() -> Option<(bool, String)> {
        unsafe {
            let subkey = wide(INTERNET_SETTINGS_KEY);
            let mut hkey: HKEY = null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
                return None;
            }

            let val_en = wide("ProxyEnable");
            let mut ty: u32 = 0;
            let mut dword: u32 = 0;
            let mut size = size_of::<u32>() as u32;
            let enabled = RegQueryValueExW(
                hkey,
                val_en.as_ptr(),
                null_mut(),
                &mut ty,
                (&mut dword as *mut u32).cast::<u8>(),
                &mut size,
            ) == 0
                && dword != 0;

            let val_srv = wide("ProxyServer");
            let mut buf = vec![0u16; 512];
            let mut bytes = (buf.len() * 2) as u32;
            let mut server = String::new();
            if RegQueryValueExW(
                hkey,
                val_srv.as_ptr(),
                null_mut(),
                &mut ty,
                buf.as_mut_ptr().cast::<u8>(),
                &mut bytes,
            ) == 0
            {
                let words = (bytes as usize) / 2;
                let end = buf[..words].iter().position(|&c| c == 0).unwrap_or(words);
                server = String::from_utf16_lossy(&buf[..end]);
            }

            RegCloseKey(hkey);
            Some((enabled, server))
        }
    }

    pub fn enable_system_proxy(addr: &str) -> Result<(), String> {
        unsafe {
            let subkey = wide(INTERNET_SETTINGS_KEY);
            let mut hkey: HKEY = null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
                return Err("Не удалось открыть ветку реестра Internet Settings".to_string());
            }

            let k_srv = wide("ProxyServer");
            let v_srv = wide(addr);
            let s1 = RegSetValueExW(
                hkey,
                k_srv.as_ptr(),
                0,
                REG_SZ,
                v_srv.as_ptr().cast::<u8>(),
                (v_srv.len() * 2) as u32,
            );

            let k_ov = wide("ProxyOverride");
            let v_ov = wide("localhost;127.*;10.*;172.16.*;192.168.*;<local>");
            let _ = RegSetValueExW(
                hkey,
                k_ov.as_ptr(),
                0,
                REG_SZ,
                v_ov.as_ptr().cast::<u8>(),
                (v_ov.len() * 2) as u32,
            );

            let k_en = wide("ProxyEnable");
            let val: u32 = 1;
            let s2 = RegSetValueExW(
                hkey,
                k_en.as_ptr(),
                0,
                REG_DWORD,
                (&val as *const u32).cast::<u8>(),
                size_of::<u32>() as u32,
            );

            RegCloseKey(hkey);
            notify_wininet();

            if s1 != 0 || s2 != 0 {
                return Err("Не удалось записать параметры системного прокси".to_string());
            }
            Ok(())
        }
    }

    pub fn disable_system_proxy() -> Result<(), String> {
        unsafe {
            let subkey = wide(INTERNET_SETTINGS_KEY);
            let mut hkey: HKEY = null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
                return Err("Не удалось открыть ветку реестра Internet Settings".to_string());
            }
            let k_en = wide("ProxyEnable");
            let val: u32 = 0;
            let status = RegSetValueExW(
                hkey,
                k_en.as_ptr(),
                0,
                REG_DWORD,
                (&val as *const u32).cast::<u8>(),
                size_of::<u32>() as u32,
            );
            RegCloseKey(hkey);
            notify_wininet();
            if status != 0 {
                return Err("Не удалось отключить системный прокси".to_string());
            }
            Ok(())
        }
    }

    pub fn is_elevated() -> bool {
        unsafe {
            let mut token: HANDLE = null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elev: TOKEN_ELEVATION = zeroed();
            let mut ret_len: u32 = 0;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                (&mut elev as *mut TOKEN_ELEVATION).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            );
            CloseHandle(token);
            ok != 0 && elev.TokenIsElevated != 0
        }
    }

    pub fn relaunch_elevated() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("Путь exe не найден: {e}"))?;
        let verb = wide("runas");
        let file = wide(&exe.to_string_lossy());
        let rc = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), null(), null(), SW_SHOW as i32) };
        if (rc as isize) <= 32 {
            return Err("Перезапуск от имени администратора отклонён".to_string());
        }
        Ok(())
    }

    pub fn focus_window_by_title(window_title: &str) {
        unsafe {
            let title = wide(window_title);
            let hwnd = FindWindowW(null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }

    pub fn apply_window_rounding(window_title: &str) {
        unsafe {
            let title = wide(window_title);
            let hwnd = FindWindowW(null(), title.as_ptr());
            if !hwnd.is_null() {
                let pref: u32 = 2; // DWMWCP_ROUND
                DwmSetWindowAttribute(
                    hwnd,
                    33, // DWMWA_WINDOW_CORNER_PREFERENCE
                    (&pref as *const u32).cast(),
                    size_of::<u32>() as u32,
                );
            }
        }
    }

    pub fn open_folder(path: &std::path::Path) {
        let verb = wide("open");
        let file = wide(&path.to_string_lossy());
        unsafe {
            ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                null(),
                null(),
                SW_SHOW as i32,
            );
        }
    }

    pub fn acquire_single_instance(window_title: &str) -> Option<SingleInstanceGuard> {
        unsafe {
            let name = wide("Local\\RemontyashRelay_SingleInstance_v2");
            let handle = CreateMutexW(null(), 1, name.as_ptr());
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return Some(SingleInstanceGuard { _raw: 0 });
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                focus_window_by_title(window_title);
                return None;
            }
            Some(SingleInstanceGuard {
                _raw: handle as usize,
            })
        }
    }

    pub fn create_kill_on_close_job() -> Result<HANDLE, String> {
        unsafe {
            let job = CreateJobObjectW(null(), null());
            if job.is_null() {
                return Err("Не удалось создать Windows Job Object".to_string());
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                CloseHandle(job);
                return Err("Не удалось настроить JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE".to_string());
            }
            Ok(job)
        }
    }

    pub fn assign_to_job(job: HANDLE, proc_handle: HANDLE) -> Result<(), String> {
        unsafe {
            if AssignProcessToJobObject(job, proc_handle) == 0 {
                return Err("Не удалось привязать дочерний процесс к Job Object".to_string());
            }
            Ok(())
        }
    }
}
