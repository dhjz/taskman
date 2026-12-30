use std::sync::OnceLock;
use std::sync::mpsc::Sender;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, GlobalFree, HANDLE, HWND, LPARAM, LRESULT,
    POINT, WPARAM,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GetProcessHeap, GlobalAlloc, GlobalLock, GlobalUnlock,
};
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, GetCurrentProcess, OpenEventW, SetEvent,
    SetProcessWorkingSetSize, WaitForSingleObject,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW, Shell_NotifyIconW, ShellExecuteExW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, IMAGE_ICON, LoadImageW, MF_GRAYED, MF_SEPARATOR,
    MF_STRING, PostMessageW, RegisterClassW, RegisterWindowMessageW, SW_SHOWNORMAL,
    SetForegroundWindow, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_HOTKEY, WM_LBUTTONUP,
    WM_QUIT, WM_RBUTTONUP, WM_USER, WNDCLASSW,
};

use crate::config::ParsedHotkey;

const MUTEX_NAME: &str = "Local\\TaskMan.CPUI.SingleInstance\0";
const WAKE_EVENT: &str = "Local\\TaskMan.CPUI.Wake\0";
const WM_TRAY: u32 = WM_USER + 201;
const WM_APPLY_HOTKEY: u32 = WM_USER + 202;
const TRAY_UID: u32 = 1;
const HOTKEY_ID: i32 = 0x544D;
const IFEO_SUBKEY: &str =
    "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe\0";
const RUN_SUBKEY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run\0";
const RUN_VALUE_NAME: &str = "TaskMan\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    Toggle,
    OpenSettings,
    #[cfg_attr(not(feature = "plugin-taskbar"), allow(dead_code))]
    OpenJumpList,
    TogglePlugin(usize),
    ToggleAutostart,
    RelaunchAdmin,
    CheckUpdate,
    Quit,
}

enum HotkeyCmd {
    Set(Option<ParsedHotkey>, Sender<Result<(), String>>),
}

static TRAY_TX: OnceLock<Sender<TrayEvent>> = OnceLock::new();
static WAKE_FN: OnceLock<cpui::Waker> = OnceLock::new();
static HOTKEY_CMD: OnceLock<std::sync::Mutex<Option<HotkeyCmd>>> = OnceLock::new();
static TRAY_LAN_IPS: OnceLock<std::sync::Mutex<Vec<String>>> = OnceLock::new();
static PLUGIN_MENU_LABELS: OnceLock<Vec<String>> = OnceLock::new();
static TASKBAR_CREATED_MSG: OnceLock<u32> = OnceLock::new();

pub fn set_plugin_menu_labels(labels: Vec<String>) {
    let _ = PLUGIN_MENU_LABELS.set(labels);
}

const CF_UNICODETEXT: u32 = 13;

pub fn set_tray_lan_ips(ips: &[String]) {
    let lock = TRAY_LAN_IPS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    if let Ok(mut guard) = lock.lock() {
        guard.clear();
        guard.extend(ips.iter().take(3).cloned());
    }
}

fn copy_text_to_clipboard(hwnd: HWND, text: &str) {
    let wide = wide_z(text);
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        let _ = EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if !hmem.is_null() {
            let ptr = GlobalLock(hmem) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                GlobalUnlock(hmem);
                if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
                    GlobalFree(hmem);
                }
            } else {
                GlobalFree(hmem);
            }
        }
        let _ = CloseClipboard();
    }
}

pub struct TrayHandle {
    hwnd: usize,
}

impl TrayHandle {
    /// Registers or unregisters the global wake hotkey on the tray message thread.
    pub fn apply_hotkey(&self, hk: Option<ParsedHotkey>) -> Result<(), String> {
        let hwnd = self.hwnd as HWND;
        if hwnd.is_null() {
            return Err("后台消息窗口尚未就绪".into());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let slot = HOTKEY_CMD.get_or_init(|| std::sync::Mutex::new(None));
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(HotkeyCmd::Set(hk, tx));
        }
        unsafe {
            PostMessageW(hwnd, WM_APPLY_HOTKEY, 0, 0);
        }
        rx.recv_timeout(std::time::Duration::from_secs(2))
            .unwrap_or_else(|_| Err("快捷键注册超时".into()))
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        let hwnd = self.hwnd as HWND;
        if !hwnd.is_null() {
            unsafe {
                UnregisterHotKey(hwnd, HOTKEY_ID);
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = TRAY_UID;
                Shell_NotifyIconW(NIM_DELETE, &nid);
                PostMessageW(hwnd, WM_QUIT, 0, 0);
            }
        }
    }
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_elevated() -> bool {
    argus_core::privilege::is_elevated()
}

/// Returns `true` if this is the first running instance; otherwise wakes the
/// existing instance and returns `false`.
pub fn claim_single_instance() -> bool {
    let name: Vec<u16> = MUTEX_NAME.encode_utf16().collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if handle.is_null() {
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let ev_name: Vec<u16> = WAKE_EVENT.encode_utf16().collect();
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
            if !ev.is_null() {
                SetEvent(ev);
                CloseHandle(ev);
            }
            CloseHandle(handle);
            return false;
        }
        true
    }
}

/// Initializes wake-event listener, tray icon, and global hotkey host thread.
pub fn init_tray_and_wake(
    tx: Sender<TrayEvent>,
    waker: cpui::Waker,
    initial_hotkey: Option<ParsedHotkey>,
) -> TrayHandle {
    let _ = TRAY_TX.set(tx.clone());
    let _ = WAKE_FN.set(waker.clone());
    let _ = HOTKEY_CMD.get_or_init(|| std::sync::Mutex::new(None));

    std::thread::spawn(move || {
        let ev_name: Vec<u16> = WAKE_EVENT.encode_utf16().collect();
        let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, ev_name.as_ptr()) };
        if ev.is_null() {
            return;
        }
        loop {
            let res = unsafe { WaitForSingleObject(ev as HANDLE, u32::MAX) };
            if res == 0 {
                let _ = tx.send(TrayEvent::Show);
                waker.wake();
            }
        }
    });

    let (hwnd_tx, hwnd_rx) = std::sync::mpsc::channel::<usize>();
    std::thread::spawn(move || unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let cls_name = wide_z("TaskManCpuiTrayClass");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(tray_wndproc);
        wc.hInstance = hinst;
        wc.lpszClassName = cls_name.as_ptr();
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            cls_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            let _ = hwnd_tx.send(0);
            return;
        }

        let tc_name = wide_z("TaskbarCreated");
        let _ = TASKBAR_CREATED_MSG.set(RegisterWindowMessageW(tc_name.as_ptr()));
        let nid = add_tray_icon(hwnd, hinst);

        if let Some(hk) = initial_hotkey {
            RegisterHotKey(hwnd, HOTKEY_ID, hk.mods, hk.vk);
        }

        let _ = hwnd_tx.send(hwnd as usize);

        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UnregisterHotKey(hwnd, HOTKEY_ID);
        Shell_NotifyIconW(NIM_DELETE, &nid);
        DestroyWindow(hwnd);
    });

    let hwnd = hwnd_rx.recv().unwrap_or(0);
    TrayHandle { hwnd }
}

unsafe fn add_tray_icon(hwnd: HWND, hinst: *mut core::ffi::c_void) -> NOTIFYICONDATAW {
    let icon = unsafe { LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 16, 16, 0) };
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_UID;
    nid.uFlags = NIF_MESSAGE | NIF_TIP | if !icon.is_null() { NIF_ICON } else { 0 };
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon;
    let tip: Vec<u16> = "TaskMan — 任务管理器".encode_utf16().collect();
    let n = tip.len().min(nid.szTip.len() - 1);
    nid.szTip[..n].copy_from_slice(&tip[..n]);
    unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
    nid
}

unsafe extern "system" fn tray_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if TASKBAR_CREATED_MSG.get().is_some_and(|&m| m != 0 && msg == m) {
        let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
        let _ = unsafe { add_tray_icon(hwnd, hinst) };
        return 0;
    }
    match msg {
        WM_TRAY => {
            match lparam as u32 {
                WM_LBUTTONUP => emit(TrayEvent::Toggle),
                WM_RBUTTONUP => unsafe { show_tray_menu(hwnd) },
                _ => {}
            }
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_ID {
                emit(TrayEvent::Toggle);
            }
            0
        }
        WM_APPLY_HOTKEY => {
            let cmd = HOTKEY_CMD
                .get()
                .and_then(|m| m.lock().ok())
                .and_then(|mut g| g.take());
            if let Some(HotkeyCmd::Set(hk, reply)) = cmd {
                unsafe {
                    UnregisterHotKey(hwnd, HOTKEY_ID);
                    match hk {
                        None => {
                            let _ = reply.send(Ok(()));
                        }
                        Some(h) => {
                            if RegisterHotKey(hwnd, HOTKEY_ID, h.mods, h.vk) != 0 {
                                let _ = reply.send(Ok(()));
                            } else {
                                let _ = reply.send(Err("注册失败：该快捷键可能已被其他程序占用".into()));
                            }
                        }
                    }
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn emit(ev: TrayEvent) {
    if let Some(tx) = TRAY_TX.get() {
        let _ = tx.send(ev);
    }
    if let Some(w) = WAKE_FN.get() {
        w.wake();
    }
}

#[cfg_attr(not(feature = "plugin-taskbar"), allow(dead_code))]
pub fn emit_tray_event(ev: TrayEvent) {
    emit(ev);
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        return;
    }
    let append = |id: u32, label: &str, flags: u32| {
        let text = wide_z(label);
        unsafe { AppendMenuW(menu, flags, id as usize, text.as_ptr()) };
    };
    append(1, "显示 / 隐藏主窗口", MF_STRING);
    append(2, "打开系统服务 (services.msc)", MF_STRING);
    append(3, "设置", MF_STRING);
    let autostart_flags = MF_STRING | if is_autostart_enabled() { 0x0008 } else { 0 }; // MF_CHECKED
    append(6, "开机自启", autostart_flags);
    if !is_elevated() {
        append(4, "以管理员身份重启", MF_STRING);
    }
    append(7, "检查更新", MF_STRING);
    let plugin_labels = PLUGIN_MENU_LABELS.get().map(Vec::as_slice).unwrap_or(&[]);
    if !plugin_labels.is_empty() {
        unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null()) };
        for (i, label) in plugin_labels.iter().enumerate() {
            append(200 + i as u32, label, MF_STRING);
        }
    }
    let lan_ips: Vec<String> = TRAY_LAN_IPS
        .get()
        .and_then(|m| m.lock().ok())
        .map(|g| g.clone())
        .unwrap_or_default();
    if !lan_ips.is_empty() {
        unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null()) };
        for (i, ip) in lan_ips.iter().enumerate() {
            append(100 + i as u32, ip, MF_STRING);
        }
    }
    unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null()) };
    append(
        0,
        &format!("TaskMan v{}", env!("CARGO_PKG_VERSION")),
        MF_STRING | MF_GRAYED,
    );
    append(5, "退出", MF_STRING);

    unsafe { SetForegroundWindow(hwnd) };
    let mut pos = POINT { x: 0, y: 0 };
    let picked = if unsafe { GetCursorPos(&mut pos) } != 0 {
        unsafe {
            TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pos.x,
                pos.y,
                0,
                hwnd,
                std::ptr::null(),
            )
        }
    } else {
        0
    };
    unsafe { DestroyMenu(menu) };

    if picked >= 200 {
        emit(TrayEvent::TogglePlugin((picked - 200) as usize));
        return;
    }
    if picked >= 100 {
        if let Some(ip) = lan_ips.get((picked - 100) as usize) {
            copy_text_to_clipboard(hwnd, ip);
        }
        return;
    }

    match picked {
        1 => emit(TrayEvent::Toggle),
        2 => open_services_msc(),
        3 => emit(TrayEvent::OpenSettings),
        4 => emit(TrayEvent::RelaunchAdmin),
        5 => emit(TrayEvent::Quit),
        6 => emit(TrayEvent::ToggleAutostart),
        7 => emit(TrayEvent::CheckUpdate),
        _ => {}
    }
}

pub fn trim_memory() {
    unsafe {
        let _ = GetProcessHeap();
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// Opens Windows built-in Services MMC snap-in (`services.msc`).
pub fn open_services_msc() {
    let _ = open_system_tool("services.msc", None);
}

/// Launches a Windows shell item / snap-in (e.g. `services.msc`, `control.exe`, `regedit.exe`).
pub fn open_system_tool(file: &str, params: Option<&str>) -> Result<(), String> {
    open_system_tool_verb("open", file, params)
}

/// Launches a Windows shell item / program elevated (triggers UAC if not already admin).
pub fn open_system_tool_as_admin(file: &str, params: Option<&str>) -> Result<(), String> {
    open_system_tool_verb("runas", file, params)
}

fn open_system_tool_verb(verb: &str, file: &str, params: Option<&str>) -> Result<(), String> {
    let op = wide_z(verb);
    let file_w = wide_z(file);
    let params_w = params.map(wide_z);
    let params_ptr = params_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
    let ret = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file_w.as_ptr(),
            params_ptr,
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (ret as isize) > 32 {
        Ok(())
    } else {
        Err(format!("无法启动 {file}（错误码 {}）", ret as isize))
    }
}

/// Opens Windows built-in Task Manager (`Taskmgr.exe`).
/// If IFEO replacement is active, returns an informative error instead of looping back to TaskMan.
pub fn open_system_taskmgr() -> Result<(), String> {
    if is_taskmgr_replaced() {
        return Err("当前已启用 Ctrl+Shift+Esc 接管，请先在“设置”中取消勾选再打开原生任务管理器".into());
    }
    let op = wide_z("open");
    let file = wide_z(r"C:\Windows\System32\Taskmgr.exe");
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if rc > 32 {
        Ok(())
    } else {
        Err("无法启动 Windows 系统任务管理器".into())
    }
}

/// Opens File Explorer and selects the given executable path.
pub fn open_file_location(path: &str) -> Result<(), String> {
    if !std::path::Path::new(path).exists() {
        return Err("文件不存在或无法访问".into());
    }
    let op = wide_z("open");
    let file = wide_z("explorer.exe");
    let args = wide_z(&format!("/select,\"{path}\""));
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if rc > 32 {
        Ok(())
    } else {
        Err("无法打开文件位置".into())
    }
}

/// Opens Windows native file Properties sheet.
pub fn show_file_properties(path: &str) -> Result<(), String> {
    let verb = wide_z("properties");
    let file = wide_z(path);
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = 0x0000_000C; // SEE_MASK_INVOKEIDLIST
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = file.as_ptr();
    sei.nShow = SW_SHOWNORMAL;
    let ok = unsafe { ShellExecuteExW(&mut sei) };
    if ok != 0 {
        Ok(())
    } else {
        Err("无法打开属性对话框".into())
    }
}

/// Runs a command/executable (optionally elevated via UAC).
pub fn run_new_task(cmd: &str, as_admin: bool) -> Result<(), String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Err("请输入命令或程序路径".into());
    }
    let (file_part, args_part) = if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            (&rest[..end], rest[end + 1..].trim())
        } else {
            (rest, "")
        }
    } else if let Some((f, a)) = trimmed.split_once(' ') {
        (f, a.trim())
    } else {
        (trimmed, "")
    };
    let verb = wide_z(if as_admin { "runas" } else { "open" });
    let file = wide_z(file_part);
    let args = if args_part.is_empty() {
        None
    } else {
        Some(wide_z(args_part))
    };
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            args.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if rc > 32 {
        Ok(())
    } else {
        Err(if as_admin {
            "启动失败或已取消 UAC 授权".into()
        } else {
            format!("无法启动：{file_part}")
        })
    }
}

/// Relaunches current TaskMan executable with Administrator rights.
pub fn relaunch_as_admin() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("无法获取当前路径：{e}"))?;
    let verb = wide_z("runas");
    let file = wide_z(&exe.to_string_lossy());
    let params = wide_z("--elevated-handoff");
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if rc > 32 {
        Ok(())
    } else {
        Err("已取消管理员授权或提权失败".into())
    }
}

/// Opens a native Windows file picker for the File Lock Checker.
pub fn pick_file_dialog() -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let filter = wide_z("所有文件 (*.*)\0*.*\0");
    let title = wide_z("选择要检测占用的文件");
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    if unsafe { GetOpenFileNameW(&mut ofn) } != 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    } else {
        None
    }
}

/// Checks whether TaskMan is registered under HKCU Run for autostart at logon.
pub fn is_autostart_enabled() -> bool {
    use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
    let subkey: Vec<u16> = RUN_SUBKEY.encode_utf16().collect();
    let val_name: Vec<u16> = RUN_VALUE_NAME.encode_utf16().collect();
    let mut hkey = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return false;
        }
        let mut typ = 0u32;
        let mut len = 0u32;
        let rc = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null_mut(),
            &mut typ,
            std::ptr::null_mut(),
            &mut len,
        );
        RegCloseKey(hkey);
        rc == 0 && len > 0
    }
}

/// Enables or disables TaskMan autostart under HKCU Run (no admin required).
pub fn set_autostart_enabled(enable: bool) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
    let subkey: Vec<u16> = RUN_SUBKEY.encode_utf16().collect();
    let val_name: Vec<u16> = RUN_VALUE_NAME.encode_utf16().collect();
    unsafe {
        if enable {
            let exe = std::env::current_exe().map_err(|e| format!("无法获取路径：{e}"))?;
            let value = wide_z(&format!("\"{}\" --hidden", exe.to_string_lossy()));
            let mut hkey = std::ptr::null_mut();
            let mut disp = 0u32;
            let rc = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                std::ptr::null_mut(),
                0,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut hkey,
                &mut disp,
            );
            if rc != 0 {
                return Err(format!("无法打开自启注册表键 (错误 {rc})"));
            }
            let rc2 = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            );
            RegCloseKey(hkey);
            if rc2 != 0 {
                return Err(format!("写入开机自启失败 (错误 {rc2})"));
            }
        } else {
            let mut hkey = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
                return Ok(());
            }
            let _ = RegDeleteValueW(hkey, val_name.as_ptr());
            RegCloseKey(hkey);
        }
    }
    Ok(())
}

/// Checks if IFEO `taskmgr.exe` Debugger currently points to this TaskMan executable.
pub fn is_taskmgr_replaced() -> bool {
    let subkey: Vec<u16> = IFEO_SUBKEY.encode_utf16().collect();
    let val_name = wide_z("Debugger");
    let mut hkey = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return false;
        }
        let mut typ = 0u32;
        let mut len = 0u32;
        let ok = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null_mut(),
            &mut typ,
            std::ptr::null_mut(),
            &mut len,
        );
        if ok != 0 || len == 0 {
            RegCloseKey(hkey);
            return false;
        }
        let mut data = vec![0u16; (len as usize / 2) + 1];
        let ok2 = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null_mut(),
            &mut typ,
            data.as_mut_ptr().cast(),
            &mut len,
        );
        RegCloseKey(hkey);
        if ok2 != 0 {
            return false;
        }
        let end = data.iter().position(|&c| c == 0).unwrap_or(data.len());
        let debugger = String::from_utf16_lossy(&data[..end]);
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        !exe.is_empty()
            && debugger
                .trim()
                .trim_matches('"')
                .eq_ignore_ascii_case(&exe)
    }
}

/// Writes or removes IFEO `taskmgr.exe` `Debugger` value directly (requires Admin).
pub fn apply_taskmgr_replace_direct(enable: bool) -> Result<(), String> {
    let subkey: Vec<u16> = IFEO_SUBKEY.encode_utf16().collect();
    let val_name = wide_z("Debugger");
    unsafe {
        if enable {
            let exe = std::env::current_exe().map_err(|e| format!("无法获取路径：{e}"))?;
            let value = wide_z(&format!("\"{}\"", exe.to_string_lossy()));
            let mut hkey = std::ptr::null_mut();
            let mut disp = 0u32;
            let rc = RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                subkey.as_ptr(),
                0,
                std::ptr::null_mut(),
                0,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut hkey,
                &mut disp,
            );
            if rc != 0 {
                return Err(format!("无法打开注册表键 (错误 {rc})"));
            }
            let rc2 = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            );
            RegCloseKey(hkey);
            if rc2 != 0 {
                return Err(format!("写入 IFEO 注册表失败 (错误 {rc2})"));
            }
        } else {
            let mut hkey = std::ptr::null_mut();
            let rc =
                RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey);
            if rc != 0 {
                return Ok(());
            }
            let _ = RegDeleteValueW(hkey, val_name.as_ptr());
            RegCloseKey(hkey);
        }
    }
    Ok(())
}

/// Toggles IFEO `Ctrl+Shift+Esc` replacement, requesting a single UAC prompt when needed.
pub fn set_taskmgr_replaced(enable: bool) -> Result<bool, String> {
    if is_elevated() {
        apply_taskmgr_replace_direct(enable)?;
        return Ok(is_taskmgr_replaced());
    }
    let exe = std::env::current_exe().map_err(|e| format!("无法获取路径：{e}"))?;
    let verb = wide_z("runas");
    let file = wide_z(&exe.to_string_lossy());
    let flag = if enable { "on" } else { "off" };
    let params = wide_z(&format!("--taskmgr-replace {flag}"));
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = file.as_ptr();
    sei.lpParameters = params.as_ptr();
    sei.nShow = 0; // SW_HIDE
    let ok = unsafe { ShellExecuteExW(&mut sei) };
    if ok == 0 {
        return Err("已取消 UAC 授权".into());
    }
    if !sei.hProcess.is_null() {
        unsafe {
            WaitForSingleObject(sei.hProcess, 10_000);
            CloseHandle(sei.hProcess);
        }
    }
    let actual = is_taskmgr_replaced();
    if actual == enable {
        Ok(actual)
    } else {
        Err("设置未生效，请以管理员身份重试".into())
    }
}

fn find_main_window() -> Option<HWND> {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

    struct FindCtx {
        pid: u32,
        hwnd: HWND,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
        let ctx = unsafe { &mut *(lparam as *mut FindCtx) };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid != ctx.pid {
            return 1;
        }
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return 1;
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if copied <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..copied as usize]);
        if title == "TaskMan" {
            ctx.hwnd = hwnd;
            return 0;
        }
        1
    }

    let mut ctx = FindCtx {
        pid: unsafe { GetCurrentProcessId() },
        hwnd: std::ptr::null_mut(),
    };
    unsafe {
        EnumWindows(Some(enum_proc), &mut ctx as *mut FindCtx as LPARAM);
    }
    if ctx.hwnd.is_null() {
        None
    } else {
        Some(ctx.hwnd)
    }
}

/// Applies native Windows 11 DWM rounded corners (DWMWCP_ROUND) to the main borderless window.
pub fn apply_main_window_corners() {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };

    if let Some(hwnd) = find_main_window() {
        let pref: u32 = DWMWCP_ROUND as u32;
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &pref as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
        };
    }
}
