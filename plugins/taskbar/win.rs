//! 任务栏内嵌快捷菜单按钮：SetParent 到 `Shell_TrayWnd`，UpdateLayeredWindow 透明渲染，
//! 点击弹出与 `JumpList` 共用的菜单，支持左/中/右/自定义位置及设置页实时更新。

use std::cell::RefCell;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::Instant;

use windows_sys::Win32::Foundation::{
    GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, SetLastError, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BeginPaint,
    BitBlt, CLEARTYPE_QUALITY, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection,
    CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FW_NORMAL, FillRect, GetStockObject,
    GetTextExtentPoint32W, HFONT, InvalidateRect, NULL_PEN, PAINTSTRUCT, RoundRect, SRCCOPY,
    ScreenToClient, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, REG_DWORD, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DI_NORMAL, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, DrawIconEx, FindWindowExW, FindWindowW,
    GW_CHILD, GWL_STYLE, GetClientRect, GetMessageW, GetParent, GetSystemMetrics, GetWindow,
    GetWindowLongPtrW, GetWindowRect, HICON, HWND_MESSAGE, HWND_TOP, IDC_ARROW, IsWindow,
    KillTimer, LoadCursorW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SM_CXVIRTUALSCREEN, SM_XVIRTUALSCREEN, SW_HIDE,
    SW_SHOWNA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetForegroundWindow, SetParent, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
    TrackPopupMenu, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WM_ACTIVATE, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NULL, WM_PAINT, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WM_TIMER, WM_USER, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

use super::config::{TaskbarConfig, TaskbarIcon, TaskbarPosition, parse_hex_color};
use crate::jumplist::{self, JumpListItem};
use crate::win::{self, TrayEvent};

const WM_APP_TOGGLE: u32 = WM_USER + 301;
const WM_APP_QUIT: u32 = WM_USER + 302;
const WM_APP_RELOAD: u32 = WM_USER + 303;
const WM_MOUSELEAVE: u32 = 0x02A3;
const VK_ESCAPE: usize = 0x1B;
const TIMER_SYNC: usize = 1;
const ID_MANAGE_JUMPLIST: u32 = 1;
const ID_HIDE_BTN: u32 = 2;

static PENDING_CFG: Mutex<Option<TaskbarConfig>> = Mutex::new(None);
static PAINT_LOGGED: AtomicBool = AtomicBool::new(false);

struct PopupItem {
    item: JumpListItem,
    hicon: HICON,
}

struct PopupCtx {
    hwnd: HWND,
    items: Vec<PopupItem>,
    font: HFONT,
    dpi: u32,
    light_theme: bool,
    hovered: Option<usize>,
    tracking_leave: bool,
    pad_y: i32,
    row_h: i32,
}

impl Drop for PopupCtx {
    fn drop(&mut self) {
        unsafe {
            for it in &self.items {
                if !it.hicon.is_null() {
                    DestroyIcon(it.hicon);
                }
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<TaskbarState>> = const { RefCell::new(None) };
    static POPUP: RefCell<Option<PopupCtx>> = const { RefCell::new(None) };
    static LAST_POPUP_CLOSE: RefCell<Option<Instant>> = const { RefCell::new(None) };
}

struct TaskbarState {
    cfg: TaskbarConfig,
    btn_hwnd: HWND,
    tray_hwnd: HWND,
    font: HFONT,
    last_rect: (i32, i32, i32, i32),
    dpi: u32,
    light_theme: bool,
    visible: bool,
    hovered: bool,
    tracking_leave: bool,
    taskbar_created_msg: u32,
}

impl Drop for TaskbarState {
    fn drop(&mut self) {
        unsafe {
            if !self.btn_hwnd.is_null() && IsWindow(self.btn_hwnd) != 0 {
                DestroyWindow(self.btn_hwnd);
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
        }
    }
}

pub struct TaskbarController {
    msg_hwnd: usize,
    thread: Option<JoinHandle<()>>,
}

impl TaskbarController {
    pub fn toggle(&self) {
        if self.msg_hwnd != 0 {
            unsafe { PostMessageW(self.msg_hwnd as HWND, WM_APP_TOGGLE, 0, 0) };
        }
    }

    pub fn reload(&self, cfg: TaskbarConfig) {
        if let Ok(mut g) = PENDING_CFG.lock() {
            *g = Some(cfg);
        }
        if self.msg_hwnd != 0 {
            unsafe { PostMessageW(self.msg_hwnd as HWND, WM_APP_RELOAD, 0, 0) };
        }
    }

    pub fn shutdown(&mut self) {
        if self.msg_hwnd != 0 {
            unsafe { PostMessageW(self.msg_hwnd as HWND, WM_APP_QUIT, 0, 0) };
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub fn spawn(cfg: TaskbarConfig) -> Option<TaskbarController> {
    let (tx, rx) = channel::<Result<usize, String>>();
    let thread = std::thread::Builder::new()
        .name("taskman-taskbar-plugin".into())
        .spawn(move || {
            run_thread(cfg, tx);
        })
        .ok()?;

    match rx.recv() {
        Ok(Ok(msg_hwnd)) => Some(TaskbarController {
            msg_hwnd,
            thread: Some(thread),
        }),
        _ => {
            let _ = thread.join();
            None
        }
    }
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn log_line(msg: &str) {
    let dir = crate::config::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("taskbar-plugin.log"))
    {
        let _ = writeln!(f, "{msg}");
    }
}

fn log_reset(msg: &str) {
    let dir = crate::config::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("taskbar-plugin.log"), format!("{msg}\n"));
}

fn is_taskbar_light_theme() -> bool {
    let subkey = wide_z(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value_name = wide_z("SystemUsesLightTheme");
    unsafe {
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != 0
        {
            return false;
        }
        let mut val: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let mut typ: u32 = 0;
        let rc = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut typ,
            &mut val as *mut u32 as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        rc == 0 && typ == REG_DWORD && val != 0
    }
}

unsafe fn make_font(dpi: u32) -> HFONT {
    let face = wide_z("Microsoft YaHei UI");
    let height = -((12.0 * dpi as f32 / 96.0).round() as i32);
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

fn run_thread(cfg: TaskbarConfig, ready_tx: std::sync::mpsc::Sender<Result<usize, String>>) {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let msg_cls = wide_z("TaskManTaskbarMsg");
        let btn_cls = wide_z("TaskManTaskbarBtn");

        let mut wc_msg: WNDCLASSW = std::mem::zeroed();
        wc_msg.lpfnWndProc = Some(msg_wndproc);
        wc_msg.hInstance = hinst;
        wc_msg.lpszClassName = msg_cls.as_ptr();
        RegisterClassW(&wc_msg);

        let mut wc_btn: WNDCLASSW = std::mem::zeroed();
        wc_btn.lpfnWndProc = Some(btn_wndproc);
        wc_btn.hInstance = hinst;
        wc_btn.lpszClassName = btn_cls.as_ptr();
        wc_btn.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        RegisterClassW(&wc_btn);

        let pop_cls = wide_z("TaskManJumpMenu");
        let mut wc_pop: WNDCLASSW = std::mem::zeroed();
        wc_pop.lpfnWndProc = Some(popup_wndproc);
        wc_pop.hInstance = hinst;
        wc_pop.lpszClassName = pop_cls.as_ptr();
        wc_pop.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        RegisterClassW(&wc_pop);

        let msg_hwnd = CreateWindowExW(
            0,
            msg_cls.as_ptr(),
            msg_cls.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if msg_hwnd.is_null() {
            let _ = ready_tx.send(Err("创建插件消息窗口失败".into()));
            return;
        }

        let tc_name = wide_z("TaskbarCreated");
        let taskbar_created_msg = RegisterWindowMessageW(tc_name.as_ptr());
        let visible = cfg.enabled;

        log_reset(&format!(
            "start elevated={} enabled={} pos={} width={} offset_x={} label={:?}",
            win::is_elevated(),
            cfg.enabled,
            cfg.position.as_str(),
            cfg.width,
            cfg.offset_x,
            cfg.label
        ));

        STATE.with(|cell| {
            *cell.borrow_mut() = Some(TaskbarState {
                cfg,
                btn_hwnd: std::ptr::null_mut(),
                tray_hwnd: std::ptr::null_mut(),
                font: std::ptr::null_mut(),
                last_rect: (0, 0, 0, 0),
                dpi: 96,
                light_theme: is_taskbar_light_theme(),
                visible,
                hovered: false,
                tracking_leave: false,
                taskbar_created_msg,
            });
        });

        SetTimer(msg_hwnd, TIMER_SYNC, 1000, None);
        let _ = ready_tx.send(Ok(msg_hwnd as usize));
        ensure_attached_and_positioned(true);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        KillTimer(msg_hwnd, TIMER_SYNC);
        STATE.with(|cell| {
            let _ = cell.borrow_mut().take();
        });
        DestroyWindow(msg_hwnd);
    }
}

fn compute_target_x(
    tray: HWND,
    tray_rc: &RECT,
    pos: TaskbarPosition,
    btn_w: i32,
    offset_px: i32,
) -> Option<i32> {
    match pos {
        TaskbarPosition::Left | TaskbarPosition::Custom => Some(tray_rc.left + offset_px),
        TaskbarPosition::Center => {
            let start_cls = wide_z("Start");
            let rebar_cls = wide_z("ReBarWindow32");
            let anchor = unsafe {
                let s = FindWindowExW(tray, std::ptr::null_mut(), start_cls.as_ptr(), std::ptr::null());
                if !s.is_null() {
                    s
                } else {
                    FindWindowExW(tray, std::ptr::null_mut(), rebar_cls.as_ptr(), std::ptr::null())
                }
            };
            if anchor.is_null() {
                return None;
            }
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if unsafe { GetWindowRect(anchor, &mut rc) } == 0 {
                return None;
            }
            Some(rc.left - offset_px - btn_w)
        }
        TaskbarPosition::Right => {
            let notify_cls = wide_z("TrayNotifyWnd");
            let notify = unsafe {
                FindWindowExW(tray, std::ptr::null_mut(), notify_cls.as_ptr(), std::ptr::null())
            };
            if notify.is_null() {
                return None;
            }
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if unsafe { GetWindowRect(notify, &mut rc) } == 0 {
                return None;
            }
            Some(rc.left - offset_px - btn_w)
        }
    }
}

fn ensure_attached_and_positioned(force: bool) {
    // Snapshot state WITHOUT holding the RefCell borrow across any Win32 call.
    let Some((mut btn_hwnd, tray_hwnd, mut last_rect, mut cur_dpi, visible, pos, width, offset_x)) =
        STATE.with(|cell| {
            cell.borrow().as_ref().map(|st| {
                (
                    st.btn_hwnd,
                    st.tray_hwnd,
                    st.last_rect,
                    st.dpi,
                    st.visible,
                    st.cfg.position,
                    st.cfg.width,
                    st.cfg.offset_x,
                )
            })
        })
    else {
        return;
    };

    if !visible {
        if !btn_hwnd.is_null() && unsafe { IsWindow(btn_hwnd) } != 0 {
            unsafe { ShowWindow(btn_hwnd, SW_HIDE) };
        }
        return;
    }

    let tray_cls = wide_z("Shell_TrayWnd");
    let tray = unsafe { FindWindowW(tray_cls.as_ptr(), std::ptr::null()) };
    if tray.is_null() {
        return;
    }

    let dpi = unsafe { GetDpiForWindow(tray) }.max(96);
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };

    let need_create = btn_hwnd.is_null()
        || unsafe { IsWindow(btn_hwnd) } == 0
        || tray_hwnd != tray
        || unsafe { GetParent(btn_hwnd) } != tray;

    if need_create {
        if !btn_hwnd.is_null() && unsafe { IsWindow(btn_hwnd) } != 0 {
            unsafe { DestroyWindow(btn_hwnd) };
        }
        let btn_cls = wide_z("TaskManTaskbarBtn");
        unsafe { SetLastError(0) };
        let btn = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                btn_cls.as_ptr(),
                btn_cls.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            )
        };
        if btn.is_null() {
            log_line(&format!(
                "CreateWindowExW failed err={}",
                unsafe { GetLastError() }
            ));
            return;
        }
        unsafe {
            let style = GetWindowLongPtrW(btn, GWL_STYLE);
            let new_style = (style & !(WS_POPUP as isize))
                | (WS_CHILD | WS_CLIPSIBLINGS | WS_VISIBLE) as isize;
            SetWindowLongPtrW(btn, GWL_STYLE, new_style);
            SetLastError(0);
            let prev = SetParent(btn, tray);
            let err = GetLastError();
            let actual_parent = GetParent(btn);
            log_line(&format!(
                "attach btn=0x{:X} tray=0x{:X} prev=0x{:X} actual_parent=0x{:X} err={} dpi={}",
                btn as usize, tray as usize, prev as usize, actual_parent as usize, err, dpi
            ));
        }
        btn_hwnd = btn;
        last_rect = (0, 0, 0, 0);
        cur_dpi = 0;
        STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.btn_hwnd = btn;
                st.tray_hwnd = tray;
                st.last_rect = (0, 0, 0, 0);
                st.hovered = false;
                st.tracking_leave = false;
                st.dpi = 0;
            }
        });
    }

    if cur_dpi != dpi {
        let new_font = unsafe { make_font(dpi) };
        let old_font = STATE.with(|cell| {
            let mut g = cell.borrow_mut();
            let Some(st) = g.as_mut() else {
                return std::ptr::null_mut();
            };
            st.dpi = dpi;
            std::mem::replace(&mut st.font, new_font)
        });
        if !old_font.is_null() {
            unsafe { DeleteObject(old_font) };
        }
    }

    let mut tray_rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { GetWindowRect(tray, &mut tray_rc) } == 0 {
        return;
    }

    let scale = dpi as f32 / 96.0;
    let btn_w = (width as f32 * scale).round().max(24.0) as i32;
    let offset_px = (offset_x as f32 * scale).round() as i32;
    let btn_h = (tray_rc.bottom - tray_rc.top).max(24);
    let Some(left_screen) = compute_target_x(tray, &tray_rc, pos, btn_w, offset_px) else {
        return;
    };

    let mut pt = POINT {
        x: left_screen,
        y: tray_rc.top,
    };
    unsafe { ScreenToClient(tray, &mut pt) };

    let next_rect = (pt.x, pt.y, btn_w, btn_h);
    if force || next_rect != last_rect {
        STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.last_rect = next_rect;
            }
        });
        unsafe {
            SetWindowPos(
                btn_hwnd,
                HWND_TOP,
                pt.x,
                pt.y,
                btn_w,
                btn_h,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
            ShowWindow(btn_hwnd, SW_SHOWNA);
        }
        render_layered(btn_hwnd);
        log_line(&format!(
            "pos={} client=({},{},{}x{}) offset_x={}",
            pos.as_str(),
            pt.x,
            pt.y,
            btn_w,
            btn_h,
            offset_x
        ));
    } else if unsafe { GetWindow(tray, GW_CHILD) } != btn_hwnd {
        unsafe {
            SetWindowPos(
                btn_hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
            );
        }
    }
}

/// Signed distance to a rounded box centered at (cx, cy) with half-extents (hw, hh) and radius r.
#[inline]
fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - hw + r;
    let qy = (py - cy).abs() - hh + r;
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    out + inside - r
}

#[inline]
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = px - ax;
    let vy = py - ay;
    let ux = bx - ax;
    let uy = by - ay;
    let denom = ux * ux + uy * uy;
    let h = if denom > 0.0 {
        ((vx * ux + vy * uy) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = vx - ux * h;
    let dy = vy - uy * h;
    (dx * dx + dy * dy).sqrt()
}

fn sd_polyline(px: f32, py: f32, pts: &[(f32, f32)], closed: bool) -> f32 {
    let mut min_d = f32::MAX;
    for pair in pts.windows(2) {
        min_d = min_d.min(sd_segment(px, py, pair[0].0, pair[0].1, pair[1].0, pair[1].1));
    }
    if closed && pts.len() >= 2 {
        let a = pts[pts.len() - 1];
        let b = pts[0];
        min_d = min_d.min(sd_segment(px, py, a.0, a.1, b.0, b.1));
    }
    min_d
}

/// Signed distance to icon outline in normalized 0..24 SVG viewBox coordinates.
fn icon_stroke_sd(icon: TaskbarIcon, u: f32, v: f32) -> f32 {
    match icon {
        TaskbarIcon::Command => {
            // Exact geometric ⌘: 4 intersecting segments (6..18) + four 3/4 corner loops (r=3).
            let mut d = sd_segment(u, v, 6.0, 9.0, 18.0, 9.0)
                .min(sd_segment(u, v, 6.0, 15.0, 18.0, 15.0))
                .min(sd_segment(u, v, 9.0, 6.0, 9.0, 18.0))
                .min(sd_segment(u, v, 15.0, 6.0, 15.0, 18.0));
            for &(cx, cy, sx, sy) in &[
                (6.0f32, 6.0f32, 1.0f32, 1.0f32),
                (18.0, 6.0, -1.0, 1.0),
                (6.0, 18.0, 1.0, -1.0),
                (18.0, 18.0, -1.0, -1.0),
            ] {
                let du = u - cx;
                let dv = v - cy;
                // Skip the inner quadrant connecting directly into the straight segments.
                if du * sx <= 0.0 || dv * sy <= 0.0 {
                    let cd = (du * du + dv * dv).sqrt() - 3.0;
                    d = d.min(cd.abs());
                }
            }
            d
        }
        TaskbarIcon::Sparkle => {
            // Smooth 4-point star using 4 quadratic Bezier curves around (12,12).
            let mut min_d = f32::MAX;
            let arcs = [
                ((12.0, 2.8), (12.6, 11.4), (21.2, 12.0)),
                ((21.2, 12.0), (12.6, 12.6), (12.0, 21.2)),
                ((12.0, 21.2), (11.4, 12.6), (2.8, 12.0)),
                ((2.8, 12.0), (11.4, 11.4), (12.0, 2.8)),
            ];
            for &(p0, p1, p2) in &arcs {
                let mut prev = p0;
                for i in 1..=8 {
                    let t = i as f32 / 8.0;
                    let mt = 1.0 - t;
                    let x = mt * mt * p0.0 + 2.0 * mt * t * p1.0 + t * t * p2.0;
                    let y = mt * mt * p0.1 + 2.0 * mt * t * p1.1 + t * t * p2.1;
                    min_d = min_d.min(sd_segment(u, v, prev.0, prev.1, x, y));
                    prev = (x, y);
                }
            }
            min_d
        }
        TaskbarIcon::Bolt => {
            const PTS: &[(f32, f32)] = &[
                (13.2, 2.8),
                (5.2, 13.0),
                (10.7, 13.0),
                (9.8, 21.2),
                (18.8, 10.5),
                (13.2, 10.5),
            ];
            sd_polyline(u, v, PTS, true)
        }
        TaskbarIcon::Layers => {
            const TOP: &[(f32, f32)] = &[(12.0, 3.8), (20.0, 8.0), (12.0, 12.2), (4.0, 8.0)];
            const MID: &[(f32, f32)] = &[(4.0, 12.2), (12.0, 16.4), (20.0, 12.2)];
            const BOT: &[(f32, f32)] = &[(4.0, 16.4), (12.0, 20.6), (20.0, 16.4)];
            sd_polyline(u, v, TOP, true)
                .min(sd_polyline(u, v, MID, false))
                .min(sd_polyline(u, v, BOT, false))
        }
    }
}

#[inline]
fn blend_premul(dst: u32, r: u8, g: u8, b: u8, a: u8) -> u32 {
    let sa = a as f32 / 255.0;
    let inv = 1.0 - sa;
    let da = ((dst >> 24) & 0xFF) as f32;
    let dr = ((dst >> 16) & 0xFF) as f32;
    let dg = ((dst >> 8) & 0xFF) as f32;
    let db = (dst & 0xFF) as f32;
    let oa = (a as f32 + da * inv).round().clamp(0.0, 255.0) as u32;
    let or = (r as f32 * sa + dr * inv).round().clamp(0.0, 255.0) as u32;
    let og = (g as f32 * sa + dg * inv).round().clamp(0.0, 255.0) as u32;
    let ob = (b as f32 * sa + db * inv).round().clamp(0.0, 255.0) as u32;
    (oa << 24) | (or << 16) | (og << 8) | ob
}

fn render_layered(hwnd: HWND) {
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
        return;
    }
    let Some((dpi, light_theme, hovered, icon, icon_color, icon_size_cfg, label, font)) =
        STATE.with(|cell| {
            cell.borrow().as_ref().map(|st| {
                (
                    st.dpi,
                    st.light_theme,
                    st.hovered,
                    st.cfg.icon,
                    st.cfg.icon_color.clone(),
                    st.cfg.icon_size,
                    st.cfg.label.clone(),
                    st.font,
                )
            })
        })
    else {
        return;
    };

    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { GetClientRect(hwnd, &mut rc) } == 0 {
        return;
    }
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);
    let scale = dpi as f32 / 96.0;

    let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let mem_dc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
    let hbmp = unsafe {
        CreateDIBSection(
            mem_dc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        )
    };
    if hbmp.is_null() || bits.is_null() {
        unsafe { DeleteDC(mem_dc) };
        return;
    }

    let old_bmp = unsafe { SelectObject(mem_dc, hbmp) };
    let px_count = (w * h) as usize;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits as *mut u32, px_count) };

    // alpha=1 keeps empty button padding 100% invisible yet fully hit-testable for clicks/hover.
    pixels.fill(0x0100_0000);

    // Subtle Win11 rounded hover pill.
    if hovered {
        let (hr, hg, hb, ha) = if light_theme {
            (0u8, 0u8, 0u8, 22u8)
        } else {
            (255u8, 255u8, 255u8, 28u8)
        };
        let pad_x = 2.0 * scale;
        let pad_y = ((h as f32 / 8.0).clamp(3.0, 6.0)).round();
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let hw = (w as f32 * 0.5 - pad_x).max(2.0);
        let hh = (h as f32 * 0.5 - pad_y).max(2.0);
        let rad = 5.0 * scale;
        for y in 0..h {
            for x in 0..w {
                let d = sd_rounded_box(x as f32 + 0.5, y as f32 + 0.5, cx, cy, hw, hh, rad);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (ha as f32 * cov).round() as u8;
                    if a > 0 {
                        let idx = (y * w + x) as usize;
                        pixels[idx] = blend_premul(pixels[idx], hr, hg, hb, a);
                    }
                }
            }
        }
    }

    // Selected Fluent-style icon (command / sparkle / bolt / layers), rendered from 0..24 viewBox SDF.
    let trimmed = label.trim();
    let has_label = !trimmed.is_empty();
    let icon_size = icon_size_cfg.clamp(12, 36) as f32 * scale;
    let origin_x = if has_label {
        7.0 * scale
    } else {
        (w as f32 - icon_size) * 0.5
    };
    let origin_y = (h as f32 - icon_size) * 0.5;
    let vb_scale = icon_size / 24.0;
    let half_stroke = 0.92; // in 0..24 viewBox units (~1.4px at 18px icon)

    let (ir, ig, ib) = parse_hex_color(&icon_color).unwrap_or(if light_theme {
        (40u8, 40u8, 40u8)
    } else {
        (240u8, 240u8, 240u8)
    });
    let base_a = if hovered { 255.0 } else { 232.0 };

    let x0 = (origin_x.floor() as i32 - 2).max(0);
    let x1 = ((origin_x + icon_size).ceil() as i32 + 2).min(w);
    let y0 = (origin_y.floor() as i32 - 2).max(0);
    let y1 = ((origin_y + icon_size).ceil() as i32 + 2).min(h);
    for y in y0..y1 {
        for x in x0..x1 {
            let u = (x as f32 + 0.5 - origin_x) / vb_scale;
            let v = (y as f32 + 0.5 - origin_y) / vb_scale;
            let d = (icon_stroke_sd(icon, u, v) - half_stroke) * vb_scale;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                let a = (base_a * cov).round() as u8;
                if a > 0 {
                    let idx = (y * w + x) as usize;
                    pixels[idx] = blend_premul(pixels[idx], ir, ig, ib, a);
                }
            }
        }
    }

    if has_label {
        let text_left = (origin_x + icon_size + 5.0 * scale).round() as i32;
        if text_left < w - 4 {
            let txt = wide_z(trimmed);
            unsafe {
                let old_font = if !font.is_null() {
                    SelectObject(mem_dc, font)
                } else {
                    std::ptr::null_mut()
                };
                SetBkMode(mem_dc, TRANSPARENT as i32);
                SetTextColor(
                    mem_dc,
                    if light_theme {
                        0x001E_1E1E
                    } else {
                        0x00F0_F0F0
                    },
                );
                let mut trc = RECT {
                    left: text_left,
                    top: 0,
                    right: w - 4,
                    bottom: h,
                };
                DrawTextW(
                    mem_dc,
                    txt.as_ptr(),
                    (txt.len() - 1) as i32,
                    &mut trc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                if !old_font.is_null() {
                    SelectObject(mem_dc, old_font);
                }
            }
            // GDI DrawTextW clears alpha to 0 on painted text pixels; lift them to opaque.
            for y in 0..h {
                for x in text_left..w {
                    let p = &mut pixels[(y * w + x) as usize];
                    if (*p >> 24) == 0 {
                        *p |= 0xFF00_0000;
                    }
                }
            }
        }
    }

    let size = SIZE { cx: w, cy: h };
    let pt_src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        SetLastError(0);
        let ok = UpdateLayeredWindow(
            hwnd,
            std::ptr::null_mut(),
            std::ptr::null(),
            &size,
            mem_dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );
        if !PAINT_LOGGED.swap(true, Ordering::Relaxed) {
            log_line(&format!(
                "ulw #1 ok={} err={} w={} h={} light={} dpi={}",
                ok,
                GetLastError(),
                w,
                h,
                light_theme,
                dpi
            ));
        }
        SelectObject(mem_dc, old_bmp);
        DeleteObject(hbmp);
        DeleteDC(mem_dc);
    }
}

unsafe extern "system" fn msg_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let is_taskbar_created = STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|st| st.taskbar_created_msg != 0 && msg == st.taskbar_created_msg)
    });
    if is_taskbar_created {
        ensure_attached_and_positioned(true);
        return 0;
    }
    match msg {
        WM_TIMER => {
            if wparam == TIMER_SYNC {
                ensure_attached_and_positioned(false);
            }
            0
        }
        WM_SETTINGCHANGE => {
            let btn = STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.light_theme = is_taskbar_light_theme();
                    Some(st.btn_hwnd)
                } else {
                    None
                }
            });
            if let Some(btn) = btn {
                render_layered(btn);
            }
            ensure_attached_and_positioned(true);
            0
        }
        WM_APP_RELOAD => {
            let next = PENDING_CFG.lock().ok().and_then(|mut g| g.take());
            if let Some(cfg) = next {
                let btn = STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        st.visible = cfg.enabled;
                        st.cfg = cfg;
                        st.last_rect = (0, 0, 0, 0);
                        Some(st.btn_hwnd)
                    } else {
                        None
                    }
                });
                ensure_attached_and_positioned(true);
                if let Some(btn) = btn {
                    render_layered(btn);
                }
            }
            0
        }
        WM_APP_TOGGLE => {
            let state = STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.visible = !st.visible;
                    Some((st.btn_hwnd, st.visible))
                } else {
                    None
                }
            });
            if let Some((btn, vis)) = state
                && !btn.is_null()
                && unsafe { IsWindow(btn) } != 0
            {
                unsafe { ShowWindow(btn, if vis { SW_SHOWNA } else { SW_HIDE }) };
            }
            ensure_attached_and_positioned(true);
            0
        }
        WM_APP_QUIT => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn btn_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let (changed, need_track) = STATE.with(|cell| {
                let mut g = cell.borrow_mut();
                let Some(st) = g.as_mut() else {
                    return (false, false);
                };
                let changed = !st.hovered;
                st.hovered = true;
                let track = !st.tracking_leave;
                if track {
                    st.tracking_leave = true;
                }
                (changed, track)
            });
            if changed {
                render_layered(hwnd);
            }
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe { TrackMouseEvent(&mut tme) };
            }
            0
        }
        WM_MOUSELEAVE => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.hovered = false;
                    st.tracking_leave = false;
                }
            });
            render_layered(hwnd);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            unsafe {
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_LBUTTONUP => {
            unsafe { show_jumplist_menu(hwnd) };
            0
        }
        WM_RBUTTONUP => {
            unsafe { show_context_menu(hwnd) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn make_sized_font(dpi: u32, px: f32) -> HFONT {
    let face = wide_z("Microsoft YaHei UI");
    let height = -((px * dpi as f32 / 96.0).round() as i32);
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

fn extract_small_icon(path: &str, index: i32) -> HICON {
    let resolved = jumplist::resolve_system_path(path.trim());
    let path_w = wide_z(&resolved);
    let mut small: HICON = std::ptr::null_mut();
    let mut large: HICON = std::ptr::null_mut();
    let n = unsafe { ExtractIconExW(path_w.as_ptr(), index, &mut large, &mut small, 1) };
    if n == 0 {
        return std::ptr::null_mut();
    }
    if !large.is_null() {
        if small.is_null() {
            return large;
        }
        unsafe { DestroyIcon(large) };
    }
    small
}

fn close_popup() {
    let hwnd = POPUP.with(|cell| cell.borrow_mut().take().map(|ctx| ctx.hwnd));
    if let Some(h) = hwnd {
        LAST_POPUP_CLOSE.with(|c| *c.borrow_mut() = Some(Instant::now()));
        if !h.is_null() && unsafe { IsWindow(h) } != 0 {
            unsafe { DestroyWindow(h) };
        }
    }
}

fn popup_row_at(y: i32) -> Option<usize> {
    POPUP.with(|cell| {
        let g = cell.borrow();
        let ctx = g.as_ref()?;
        let rel = y - ctx.pad_y;
        if rel < 0 {
            return None;
        }
        let idx = (rel / ctx.row_h) as usize;
        (idx < ctx.items.len()).then_some(idx)
    })
}

unsafe fn paint_popup(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_null() {
        return;
    }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(hwnd, &mut rc) };
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);

    POPUP.with(|cell| {
        let g = cell.borrow();
        let Some(ctx) = g.as_ref() else {
            return;
        };
        let scale = ctx.dpi as f32 / 96.0;
        let (bg, hover, fg, muted) = if ctx.light_theme {
            (0x00F9_F9F9, 0x00EB_EBEB, 0x001F_1F1F, 0x0075_7575)
        } else {
            (0x002B_2B2B, 0x003C_3C3C, 0x00F5_F5F5, 0x00A2_A2A2)
        };
        unsafe {
            let mem_dc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old_bmp = SelectObject(mem_dc, bmp);

            let bg_brush = CreateSolidBrush(bg);
            FillRect(mem_dc, &rc, bg_brush);
            DeleteObject(bg_brush);

            let pad_x = (14.0 * scale).round() as i32;
            let icon_sz = (16.0 * scale).round() as i32;
            let gap = (12.0 * scale).round() as i32;

            SetBkMode(mem_dc, TRANSPARENT as i32);
            let old_font = SelectObject(mem_dc, ctx.font);
            if ctx.items.is_empty() {
                SetTextColor(mem_dc, muted);
                let empty = wide_z("暂无启用的快捷菜单项");
                let mut trc = RECT {
                    left: pad_x,
                    top: ctx.pad_y,
                    right: w - pad_x,
                    bottom: ctx.pad_y + ctx.row_h,
                };
                DrawTextW(
                    mem_dc,
                    empty.as_ptr(),
                    (empty.len() - 1) as i32,
                    &mut trc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            } else {
                for (i, it) in ctx.items.iter().enumerate() {
                    let y0 = ctx.pad_y + i as i32 * ctx.row_h;
                    if ctx.hovered == Some(i) {
                        let hb = CreateSolidBrush(hover);
                        let old_b = SelectObject(mem_dc, hb);
                        let old_p = SelectObject(mem_dc, GetStockObject(NULL_PEN));
                        let ix = (5.0 * scale).round() as i32;
                        let iy = (1.0 * scale).round() as i32;
                        let rad = (6.0 * scale).round() as i32;
                        RoundRect(
                            mem_dc,
                            ix,
                            y0 + iy,
                            w - ix,
                            y0 + ctx.row_h - iy,
                            rad,
                            rad,
                        );
                        SelectObject(mem_dc, old_p);
                        SelectObject(mem_dc, old_b);
                        DeleteObject(hb);
                    }
                    if !it.hicon.is_null() {
                        DrawIconEx(
                            mem_dc,
                            pad_x,
                            y0 + (ctx.row_h - icon_sz) / 2,
                            it.hicon,
                            icon_sz,
                            icon_sz,
                            0,
                            std::ptr::null_mut(),
                            DI_NORMAL,
                        );
                    }
                    SetTextColor(mem_dc, fg);
                    let tw = wide_z(&it.item.title);
                    let mut trc = RECT {
                        left: pad_x + icon_sz + gap,
                        top: y0,
                        right: w - pad_x,
                        bottom: y0 + ctx.row_h,
                    };
                    DrawTextW(
                        mem_dc,
                        tw.as_ptr(),
                        (tw.len() - 1) as i32,
                        &mut trc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                }
            }

            SelectObject(mem_dc, old_font);
            BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem_dc);
        }
    });

    unsafe { EndPaint(hwnd, &ps) };
}

unsafe extern "system" fn popup_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            unsafe { paint_popup(hwnd) };
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == 0 {
                close_popup();
            }
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE {
                close_popup();
            }
            0
        }
        WM_MOUSEMOVE => {
            let y = ((lparam as usize) >> 16) as i16 as i32;
            let next = popup_row_at(y);
            let (changed, need_track) = POPUP.with(|cell| {
                let mut g = cell.borrow_mut();
                let Some(ctx) = g.as_mut() else {
                    return (false, false);
                };
                let changed = ctx.hovered != next;
                ctx.hovered = next;
                let track = !ctx.tracking_leave;
                if track {
                    ctx.tracking_leave = true;
                }
                (changed, track)
            });
            if changed {
                unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
            }
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe { TrackMouseEvent(&mut tme) };
            }
            0
        }
        WM_MOUSELEAVE => {
            let changed = POPUP.with(|cell| {
                let mut g = cell.borrow_mut();
                let Some(ctx) = g.as_mut() else {
                    return false;
                };
                let c = ctx.hovered.is_some();
                ctx.hovered = None;
                ctx.tracking_leave = false;
                c
            });
            if changed {
                unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
            }
            0
        }
        WM_LBUTTONUP => {
            let y = ((lparam as usize) >> 16) as i16 as i32;
            let picked = popup_row_at(y).and_then(|idx| {
                POPUP.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .and_then(|ctx| ctx.items.get(idx))
                        .map(|it| it.item.clone())
                })
            });
            close_popup();
            if let Some(item) = picked {
                let target = jumplist::resolve_system_path(item.target.trim());
                let args = jumplist::expand_args(&item.args);
                let args_opt = if args.is_empty() {
                    None
                } else {
                    Some(args.as_str())
                };
                if item.run_as_admin {
                    let _ = win::open_system_tool_as_admin(&target, args_opt);
                } else {
                    let _ = win::open_system_tool(&target, args_opt);
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn show_jumplist_menu(btn_hwnd: HWND) {
    // Toggle closed if already open, or ignore click-up right after click-outside dismiss.
    if POPUP.with(|c| c.borrow().is_some()) {
        close_popup();
        return;
    }
    let just_closed = LAST_POPUP_CLOSE.with(|c| {
        c.borrow()
            .is_some_and(|t| t.elapsed().as_millis() < 180)
    });
    if just_closed {
        return;
    }

    let (dpi, light_theme) = STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|st| (st.dpi, st.light_theme))
            .unwrap_or((96, false))
    });
    let scale = dpi as f32 / 96.0;

    let raw_items: Vec<JumpListItem> = jumplist::load_items()
        .into_iter()
        .filter(|x| x.enabled)
        .collect();
    let items: Vec<PopupItem> = raw_items
        .into_iter()
        .map(|item| {
            let icon_src = if item.icon_file.trim().is_empty() {
                &item.target
            } else {
                &item.icon_file
            };
            let hicon = extract_small_icon(icon_src, item.icon_index);
            PopupItem { item, hicon }
        })
        .collect();

    let font = unsafe { make_sized_font(dpi, 12.5) };

    let pad_x = (14.0 * scale).round() as i32;
    let icon_sz = (16.0 * scale).round() as i32;
    let gap = (12.0 * scale).round() as i32;
    let pad_y = (6.0 * scale).round() as i32;
    let row_h = (32.0 * scale).round() as i32;

    let mut max_text = (120.0 * scale).round() as i32;
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let old = SelectObject(dc, font);
        for it in &items {
            let tw = wide_z(&it.item.title);
            let mut sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(dc, tw.as_ptr(), (tw.len() - 1) as i32, &mut sz);
            max_text = max_text.max(sz.cx);
        }
        SelectObject(dc, old);
        DeleteDC(dc);
    }

    let min_w = (224.0 * scale).round() as i32;
    let max_w = (320.0 * scale).round() as i32;
    let width = (pad_x * 2 + icon_sz + gap + max_text).clamp(min_w, max_w);
    let rows = items.len().max(1) as i32;
    let height = pad_y * 2 + rows * row_h;

    let mut brc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(btn_hwnd, &mut brc) };
    let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(800);
    let margin = (8.0 * scale).round() as i32;
    let x = ((brc.left + brc.right - width) / 2).clamp(vx + margin, vx + vw - width - margin);
    let y = if brc.top < 100 {
        brc.bottom + margin
    } else {
        brc.top - height - margin
    };

    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let cls = wide_z("TaskManJumpMenu");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            cls.as_ptr(),
            WS_POPUP,
            x,
            y,
            width,
            height,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        return;
    }

    // Native Win11 rounded corners & subtle DWM border/shadow (no Win95 bevel).
    let round_pref: u32 = DWMWCP_ROUND as u32;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &round_pref as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }

    POPUP.with(|cell| {
        *cell.borrow_mut() = Some(PopupCtx {
            hwnd,
            items,
            font,
            dpi,
            light_theme,
            hovered: None,
            tracking_leave: false,
            pad_y,
            row_h,
        });
    });

    unsafe {
        ShowWindow(hwnd, SW_SHOWNA);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

unsafe fn show_context_menu(hwnd: HWND) {
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        return;
    }
    let manage = wide_z("管理快捷菜单");
    let hide = wide_z("隐藏此按钮");
    unsafe {
        AppendMenuW(menu, MF_STRING, ID_MANAGE_JUMPLIST as usize, manage.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, ID_HIDE_BTN as usize, hide.as_ptr());
    }

    let (x, y, flags) = popup_anchor(hwnd);
    unsafe { SetForegroundWindow(hwnd) };
    let picked = unsafe { TrackPopupMenu(menu, flags, x, y, 0, hwnd, std::ptr::null()) } as u32;
    unsafe {
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
    }

    match picked {
        ID_MANAGE_JUMPLIST => win::emit_tray_event(TrayEvent::OpenJumpList),
        ID_HIDE_BTN => {
            let btn = STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.visible = false;
                    Some(st.btn_hwnd)
                } else {
                    None
                }
            });
            if let Some(btn) = btn
                && !btn.is_null()
                && unsafe { IsWindow(btn) } != 0
            {
                unsafe { ShowWindow(btn, SW_HIDE) };
            }
        }
        _ => {}
    }
}

fn popup_anchor(hwnd: HWND) -> (i32, i32, u32) {
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(hwnd, &mut rc) };
    let base = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN;
    if rc.top < 100 {
        (rc.left, rc.bottom, base | TPM_TOPALIGN)
    } else {
        (rc.left, rc.top, base | TPM_BOTTOMALIGN)
    }
}
