use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_sys::core::GUID;

const APP_ID: &str = "io.taskman.cpui";
const VT_LPWSTR: u16 = 31;
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106u32 as i32;

const CLSID_DESTINATION_LIST: GUID = GUID::from_u128(0x77f10cf0_3db5_4966_b520_b7c54fd35ed6);
const IID_ICUSTOM_DESTINATION_LIST: GUID = GUID::from_u128(0x6332debf_87b5_4670_90c0_5e57b408a49e);
const CLSID_ENUM_OBJ_COLLECTION: GUID = GUID::from_u128(0x2d3468c1_36a7_43b6_ac24_d3f02fd9607a);
const IID_IOBJECT_COLLECTION: GUID = GUID::from_u128(0x5632b1a4_e38a_400a_928a_d4cd63230295);
const IID_IOBJECT_ARRAY: GUID = GUID::from_u128(0x92ca9dcd_5622_4bba_a805_5e9f541bd8c9);
const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const IID_ISHELL_LINK_W: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const IID_ISHELL_LINK_DATA_LIST: GUID = GUID::from_u128(0x45e2b4ae_b1c3_11d0_b92f_00a0c90312e1);
const IID_IPROPERTY_STORE: GUID = GUID::from_u128(0x886d8eeb_8cf2_4446_8d02_cdba1dbdcf99);
const SLDF_RUNAS_USER: u32 = 0x0000_2000;

const PKEY_TITLE: PropertyKey = PropertyKey {
    fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9),
    pid: 2,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JumpListItem {
    pub title: String,
    pub target: String,
    #[serde(default)]
    pub args: String,
    #[serde(default)]
    pub icon_file: String,
    #[serde(default)]
    pub icon_index: i32,
    #[serde(default)]
    pub run_as_admin: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default)]
pub struct JumpListDraft {
    pub title: String,
    pub target: String,
    pub args: String,
    pub icon_file: String,
    pub run_as_admin: bool,
}

#[derive(Debug, Default)]
pub struct JumpListState {
    pub loaded: bool,
    pub items: Vec<JumpListItem>,
    pub editing_idx: Option<usize>,
    pub draft: JumpListDraft,
    pub confirm_delete: Option<usize>,
}

pub fn default_items() -> Vec<JumpListItem> {
    let item = |title: &str, target: &str, args: &str, icon_file: &str, icon_index: i32| {
        JumpListItem {
            title: title.into(),
            target: target.into(),
            args: args.into(),
            icon_file: icon_file.into(),
            icon_index,
            run_as_admin: false,
            enabled: true,
        }
    };
    vec![
        item("声音设置", "control.exe", "mmsys.cpl", "mmsys.cpl", 0),
        item("电源选项", "control.exe", "powercfg.cpl", "powercpl.dll", 0),
        item("系统服务", "mmc.exe", "services.msc", "filemgmt.dll", 0),
        item(
            "设备管理器",
            "control.exe",
            "/name Microsoft.DeviceManager",
            "devmgr.dll",
            0,
        ),
        item("程序和功能", "control.exe", "appwiz.cpl", "appwiz.cpl", 0),
        item("控制面板", "control.exe", "", "shell32.dll", 21),
        item(
            "网络共享中心",
            "control.exe",
            "/name Microsoft.NetworkAndSharingCenter",
            "netcenter.dll",
            0,
        ),
        item(
            "环境变量",
            "SystemPropertiesAdvanced.exe",
            "",
            "sysdm.cpl",
            0,
        ),
        item("注册表", "regedit.exe", "", "regedit.exe", 0),
        JumpListItem {
            run_as_admin: true,
            ..item(
                "Hosts 文件",
                "notepad.exe",
                &format!(
                    r"{}\System32\drivers\etc\hosts",
                    std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())
                ),
                "notepad.exe",
                0,
            )
        },
    ]
}

pub fn data_path() -> PathBuf {
    crate::config::data_dir().join("jumplist.json")
}

pub fn load_items() -> Vec<JumpListItem> {
    let path = data_path();
    if let Ok(text) = fs::read_to_string(&path)
        && let Ok(items) = serde_json::from_str::<Vec<JumpListItem>>(&text)
    {
        return items;
    }
    default_items()
}

pub fn save_and_apply(items: &[JumpListItem]) -> Result<(), String> {
    let path = data_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建数据目录失败：{e}"))?;
    }
    let json = serde_json::to_string_pretty(items).map_err(|e| format!("序列化失败：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("保存 jumplist.json 失败：{e}"))?;
    apply(items)
}

/// Loads persisted Jump List items (or defaults) and registers them with Windows.
pub fn register() {
    let items = load_items();
    let _ = apply(&items);
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PropertyKey {
    fmtid: GUID,
    pid: u32,
}

#[repr(C)]
struct PropVariantLpstr {
    vt: u16,
    r1: u16,
    r2: u16,
    r3: u16,
    ptr: *const u16,
    pad: u64,
}

#[repr(C)]
struct ComObj {
    vtbl: *const *const c_void,
}

#[inline]
unsafe fn com_release(obj: *mut ComObj) {
    if !obj.is_null() {
        let release: unsafe extern "system" fn(*mut ComObj) -> u32 =
            unsafe { std::mem::transmute(*(*obj).vtbl.add(2)) };
        unsafe {
            release(obj);
        }
    }
}

#[inline]
unsafe fn com_query(obj: *mut ComObj, iid: &GUID) -> Option<*mut ComObj> {
    let qi: unsafe extern "system" fn(*mut ComObj, *const GUID, *mut *mut c_void) -> i32 =
        unsafe { std::mem::transmute(*(*obj).vtbl) };
    let mut out: *mut c_void = std::ptr::null_mut();
    if unsafe { qi(obj, iid, &mut out) } >= 0 && !out.is_null() {
        Some(out as *mut ComObj)
    } else {
        None
    }
}

struct ComGuard {
    uninit: bool,
}

impl ComGuard {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
        Self {
            uninit: hr >= 0 && hr != RPC_E_CHANGED_MODE,
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninit {
            unsafe { CoUninitialize() };
        }
    }
}

/// Immediately applies the enabled items to TaskMan's Windows taskbar Jump List.
pub fn apply(items: &[JumpListItem]) -> Result<(), String> {
    let _com = ComGuard::init();
    unsafe {
        let mut cdl_raw: *mut c_void = std::ptr::null_mut();
        let hr_cdl = CoCreateInstance(
            &CLSID_DESTINATION_LIST,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ICUSTOM_DESTINATION_LIST,
            &mut cdl_raw,
        );
        if hr_cdl < 0 || cdl_raw.is_null() {
            return Err(format!("创建 Jump List 对象失败 (0x{hr_cdl:08X})"));
        }
        let cdl = cdl_raw as *mut ComObj;

        let set_app_id: unsafe extern "system" fn(*mut ComObj, *const u16) -> i32 =
            std::mem::transmute(*(*cdl).vtbl.add(3));
        let begin_list: unsafe extern "system" fn(
            *mut ComObj,
            *mut u32,
            *const GUID,
            *mut *mut c_void,
        ) -> i32 = std::mem::transmute(*(*cdl).vtbl.add(4));
        let add_user_tasks: unsafe extern "system" fn(*mut ComObj, *mut c_void) -> i32 =
            std::mem::transmute(*(*cdl).vtbl.add(7));
        let commit_list: unsafe extern "system" fn(*mut ComObj) -> i32 =
            std::mem::transmute(*(*cdl).vtbl.add(8));
        let delete_list: unsafe extern "system" fn(*mut ComObj, *const u16) -> i32 =
            std::mem::transmute(*(*cdl).vtbl.add(10));
        let abort_list: unsafe extern "system" fn(*mut ComObj) -> i32 =
            std::mem::transmute(*(*cdl).vtbl.add(11));

        let app_id_w = wide_z(APP_ID);
        let _ = set_app_id(cdl, app_id_w.as_ptr());

        let enabled: Vec<&JumpListItem> = items.iter().filter(|x| x.enabled).collect();
        if enabled.is_empty() {
            let _ = delete_list(cdl, app_id_w.as_ptr());
            com_release(cdl);
            return Ok(());
        }

        let mut min_slots = 0u32;
        let mut removed_raw: *mut c_void = std::ptr::null_mut();
        let hr_begin = begin_list(cdl, &mut min_slots, &IID_IOBJECT_ARRAY, &mut removed_raw);
        if hr_begin < 0 {
            com_release(cdl);
            return Err(format!("BeginList 失败 (0x{hr_begin:08X})"));
        }
        if !removed_raw.is_null() {
            com_release(removed_raw as *mut ComObj);
        }

        let mut col_raw: *mut c_void = std::ptr::null_mut();
        let hr_col = CoCreateInstance(
            &CLSID_ENUM_OBJ_COLLECTION,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_IOBJECT_COLLECTION,
            &mut col_raw,
        );
        if hr_col < 0 || col_raw.is_null() {
            let _ = abort_list(cdl);
            com_release(cdl);
            return Err(format!("创建集合失败 (0x{hr_col:08X})"));
        }
        let col = col_raw as *mut ComObj;
        let add_obj: unsafe extern "system" fn(*mut ComObj, *mut c_void) -> i32 =
            std::mem::transmute(*(*col).vtbl.add(5));

        for task in enabled {
            if let Some(link) = build_shell_link(task) {
                let _ = add_obj(col, link as *mut c_void);
                com_release(link);
            }
        }

        let hr_add = if let Some(arr) = com_query(col, &IID_IOBJECT_ARRAY) {
            let hr = add_user_tasks(cdl, arr as *mut c_void);
            com_release(arr);
            hr
        } else {
            -1
        };
        com_release(col);

        if hr_add < 0 {
            let _ = abort_list(cdl);
            com_release(cdl);
            return Err(format!("AddUserTasks 失败 (0x{hr_add:08X})"));
        }

        let hr_commit = commit_list(cdl);
        com_release(cdl);
        if hr_commit < 0 {
            return Err(format!("CommitList 失败 (0x{hr_commit:08X})"));
        }
    }
    Ok(())
}

unsafe fn build_shell_link(task: &JumpListItem) -> Option<*mut ComObj> {
    let mut sl_raw: *mut c_void = std::ptr::null_mut();
    if unsafe {
        CoCreateInstance(
            &CLSID_SHELL_LINK,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ISHELL_LINK_W,
            &mut sl_raw,
        )
    } < 0
        || sl_raw.is_null()
    {
        return None;
    }
    let sl = sl_raw as *mut ComObj;

    let target = resolve_system_path(task.target.trim());
    let icon_src = if task.icon_file.trim().is_empty() {
        task.target.trim()
    } else {
        task.icon_file.trim()
    };
    let icon = resolve_system_path(icon_src);
    let args = expand_args(&task.args);
    let target_w = wide_z(&target);
    let args_w = wide_z(&args);
    let title_w = wide_z(task.title.trim());
    let icon_w = wide_z(&icon);

    unsafe {
        let set_path: unsafe extern "system" fn(*mut ComObj, *const u16) -> i32 =
            std::mem::transmute(*(*sl).vtbl.add(20));
        let set_args: unsafe extern "system" fn(*mut ComObj, *const u16) -> i32 =
            std::mem::transmute(*(*sl).vtbl.add(11));
        let set_desc: unsafe extern "system" fn(*mut ComObj, *const u16) -> i32 =
            std::mem::transmute(*(*sl).vtbl.add(7));
        let set_icon: unsafe extern "system" fn(*mut ComObj, *const u16, i32) -> i32 =
            std::mem::transmute(*(*sl).vtbl.add(17));
        let set_show: unsafe extern "system" fn(*mut ComObj, i32) -> i32 =
            std::mem::transmute(*(*sl).vtbl.add(15));

        if set_path(sl, target_w.as_ptr()) < 0 {
            com_release(sl);
            return None;
        }
        let _ = set_args(sl, args_w.as_ptr());
        let _ = set_desc(sl, title_w.as_ptr());
        let _ = set_icon(sl, icon_w.as_ptr(), task.icon_index);
        let _ = set_show(sl, SW_SHOWNORMAL);

        if task.run_as_admin
            && let Some(dl) = com_query(sl, &IID_ISHELL_LINK_DATA_LIST)
        {
            let get_flags: unsafe extern "system" fn(*mut ComObj, *mut u32) -> i32 =
                std::mem::transmute(*(*dl).vtbl.add(6));
            let set_flags: unsafe extern "system" fn(*mut ComObj, u32) -> i32 =
                std::mem::transmute(*(*dl).vtbl.add(7));
            let mut flags = 0u32;
            if get_flags(dl, &mut flags) >= 0 {
                let _ = set_flags(dl, flags | SLDF_RUNAS_USER);
            }
            com_release(dl);
        }

        let Some(ps) = com_query(sl, &IID_IPROPERTY_STORE) else {
            com_release(sl);
            return None;
        };
        let pv = PropVariantLpstr {
            vt: VT_LPWSTR,
            r1: 0,
            r2: 0,
            r3: 0,
            ptr: title_w.as_ptr(),
            pad: 0,
        };
        let set_val: unsafe extern "system" fn(
            *mut ComObj,
            *const PropertyKey,
            *const PropVariantLpstr,
        ) -> i32 = std::mem::transmute(*(*ps).vtbl.add(6));
        let commit: unsafe extern "system" fn(*mut ComObj) -> i32 =
            std::mem::transmute(*(*ps).vtbl.add(7));
        let hr = set_val(ps, &PKEY_TITLE, &pv);
        let ok = hr >= 0 && commit(ps) >= 0;
        com_release(ps);
        if !ok {
            com_release(sl);
            return None;
        }
    }
    Some(sl)
}

pub(crate) fn expand_args(raw: &str) -> String {
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    raw.trim()
        .replace("%SystemRoot%", &sysroot)
        .replace("%systemroot%", &sysroot)
        .replace("%windir%", &sysroot)
}

pub(crate) fn resolve_system_path(name: &str) -> String {
    let p = Path::new(name);
    if p.is_absolute() && p.exists() {
        return name.to_string();
    }
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    for dir in [format!(r"{sysroot}\System32"), sysroot] {
        let cand = Path::new(&dir).join(name);
        if cand.exists() {
            return cand.to_string_lossy().into_owned();
        }
    }
    name.to_string()
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
