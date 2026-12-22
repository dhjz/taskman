use argus_core::actions::ActionError;
use argus_core::signatures::{Signature, State as SigState};

pub fn fmt_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;
    let b = bytes as f64;
    if b >= TIB {
        format!("{:.2} TB", b / TIB)
    } else if b >= GIB {
        format!("{:.1} GB", b / GIB)
    } else if b >= MIB {
        if b >= 100.0 * MIB {
            format!("{:.0} MB", b / MIB)
        } else {
            format!("{:.1} MB", b / MIB)
        }
    } else if b >= KIB {
        format!("{:.0} KB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

pub fn fmt_bytes_u128(bytes: u128) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;
    const PIB: f64 = TIB * 1024.0;
    let b = bytes as f64;
    if b >= PIB {
        format!("{:.2} PB", b / PIB)
    } else if b >= TIB {
        format!("{:.2} TB", b / TIB)
    } else if b >= GIB {
        format!("{:.1} GB", b / GIB)
    } else if b >= MIB {
        if b >= 100.0 * MIB {
            format!("{:.0} MB", b / MIB)
        } else {
            format!("{:.1} MB", b / MIB)
        }
    } else if b >= KIB {
        format!("{:.0} KB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

pub fn fmt_count(value: u128) -> String {
    let s = value.to_string();
    let len = s.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn fmt_rate(bytes_per_sec: u64) -> String {
    if bytes_per_sec == 0 {
        return "0".into();
    }
    format!("{}/s", fmt_bytes(bytes_per_sec))
}

/// Compact transfer rate without the `B` suffix (e.g. `123K/s`, `4.2M/s`).
pub fn fmt_rate_short(bytes_per_sec: u64) -> String {
    if bytes_per_sec == 0 {
        return "0".into();
    }
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;
    let b = bytes_per_sec as f64;
    if b >= TIB {
        format!("{:.2}T/s", b / TIB)
    } else if b >= GIB {
        format!("{:.1}G/s", b / GIB)
    } else if b >= MIB {
        if b >= 100.0 * MIB {
            format!("{:.0}M/s", b / MIB)
        } else {
            format!("{:.1}M/s", b / MIB)
        }
    } else if b >= KIB {
        format!("{:.0}K/s", b / KIB)
    } else {
        format!("{bytes_per_sec}B/s")
    }
}

pub fn fmt_rate_opt(bytes_per_sec: Option<u64>) -> String {
    match bytes_per_sec {
        Some(v) => fmt_rate(v),
        None => "—".into(),
    }
}

pub fn fmt_link_speed(bits_per_sec: u64) -> String {
    if bits_per_sec == 0 {
        return "—".into();
    }
    let mbps = bits_per_sec as f64 / 1_000_000.0;
    if mbps >= 1000.0 {
        format!("{:.1} Gbps", mbps / 1000.0)
    } else {
        format!("{mbps:.0} Mbps")
    }
}

pub fn fmt_percent(pct: f32) -> String {
    if !pct.is_finite() {
        return "—".into();
    }
    let v = pct.clamp(0.0, 100.0);
    if v == 0.0 {
        "0%".into()
    } else if v < 10.0 {
        format!("{v:.1}%")
    } else {
        format!("{v:.0}%")
    }
}

pub fn fmt_percent_int(pct: f32) -> String {
    if !pct.is_finite() {
        return "—".into();
    }
    format!("{:.0}%", pct.clamp(0.0, 100.0))
}

pub fn fmt_mhz(mhz: Option<u32>) -> String {
    match mhz {
        Some(m) if m >= 1000 => format!("{:.2} GHz", m as f64 / 1000.0),
        Some(m) if m > 0 => format!("{m} MHz"),
        _ => "—".into(),
    }
}

pub fn fmt_mhz_f32(mhz: Option<f32>) -> String {
    match mhz {
        Some(m) if m.is_finite() && m > 0.0 => {
            if m >= 1000.0 {
                format!("{:.2} GHz", m / 1000.0)
            } else {
                format!("{m:.0} MHz")
            }
        }
        _ => "—".into(),
    }
}

pub fn fmt_temp(c: Option<f32>) -> String {
    match c {
        Some(t) if t.is_finite() && t > 0.0 && t < 150.0 => format!("{t:.0} °C"),
        _ => "—".into(),
    }
}

pub fn fmt_watts(w: Option<f32>) -> String {
    match w {
        Some(v) if v.is_finite() && v >= 0.0 && v < 2000.0 => format!("{v:.1} W"),
        _ => "—".into(),
    }
}

pub fn fmt_uptime(uptime_ms: u64) -> String {
    let total_secs = uptime_ms / 1000;
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if days > 0 {
        format!("{days} 天 {hours} 小时 {mins} 分")
    } else if hours > 0 {
        format!("{hours} 小时 {mins} 分 {secs} 秒")
    } else {
        format!("{mins} 分 {secs} 秒")
    }
}

pub fn fmt_uptime_compact(uptime_ms: u64) -> String {
    let total_secs = uptime_ms / 1000;
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if days > 0 {
        format!("{days}:{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{hours:02}:{mins:02}:{secs:02}")
    }
}

pub fn fmt_signature(sig: Option<&Signature>) -> &'static str {
    match sig {
        None => "检测中/未知",
        Some(s) => match s.state {
            SigState::Embedded | SigState::Catalog | SigState::Package => "已签名",
            SigState::Unsigned => "未签名",
            SigState::Modified | SigState::Untrusted | SigState::Expired | SigState::Invalid => {
                "签名无效"
            }
            SigState::Unconfirmed | SigState::Unknown => "未知",
        },
    }
}

pub fn fmt_action_error(err: &ActionError) -> String {
    match err {
        ActionError::AccessDenied => "拒绝访问：需要管理员权限（或目标为受保护进程）".into(),
        ActionError::NotFound => "目标进程已退出或不存在".into(),
        ActionError::Critical => "该进程为系统关键进程，终止会导致蓝屏，已拒绝".into(),
        ActionError::CriticalityUnknown => "无法确认进程安全性，已拒绝操作".into(),
        ActionError::Refused => "已拒绝操作（System / Idle / TaskMan 自身）".into(),
        ActionError::StillSuspended => "进程仍处于挂起状态".into(),
        ActionError::UnsupportedPlatform => "当前平台不支持此操作".into(),
        ActionError::Ipv4Only => "仅支持 IPv4 连接".into(),
        ActionError::DesktopShell => "不能直接结束桌面 Shell 进程".into(),
        ActionError::StartupManaged => "该启动项由应用自身管理，无法在此修改".into(),
        ActionError::StartupUnavailable => "无法确认该启动项状态".into(),
        ActionError::StartupChanged => "启动项状态已变更，请刷新后重试".into(),
        ActionError::Os { code } => format!("系统调用失败 (0x{code:08X})"),
        ActionError::Shell { code } => format!("Shell 调用失败 ({code})"),
        other => format!("操作失败：{other:?}"),
    }
}

pub fn startup_location_zh(loc: &str) -> &'static str {
    match loc {
        "userRun" | "hkcuRun" => "注册表 (当前用户)",
        "machineRun" | "hklmRun" => "注册表 (所有用户)",
        "wow64Run" | "hklmRun32" => "注册表 (32位)",
        "userStartup" | "userFolder" => "启动文件夹 (当前用户)",
        "commonStartup" | "commonFolder" => "启动文件夹 (所有用户)",
        "package" | "packaged" => "商店/MSIX 应用",
        "userTask" => "计划任务 (当前用户)",
        "commonTask" => "计划任务 (所有用户)",
        "systemTask" => "计划任务 (系统)",
        "otherTask" => "计划任务",
        _ => "其他启动源",
    }
}

pub fn tcp_state_zh(state: Option<&str>) -> &'static str {
    match state {
        Some("listen") => "监听中",
        Some("established") => "已建立",
        Some("synSent") => "SYN 发送",
        Some("synReceived") => "SYN 接收",
        Some("finWait1") => "FIN 等待 1",
        Some("finWait2") => "FIN 等待 2",
        Some("closeWait") => "关闭等待",
        Some("closing") => "正在关闭",
        Some("lastAck") => "最后确认",
        Some("timeWait") => "TIME_WAIT",
        Some("closed") => "已关闭",
        None => "—",
        Some(_) => "未知",
    }
}

pub fn disk_bus_zh(bus: &str, ssd: Option<bool>) -> String {
    let media = match ssd {
        Some(true) => "SSD",
        Some(false) => "HDD",
        None => "磁盘",
    };
    let b = match bus {
        "nvme" => "NVMe",
        "sata" => "SATA",
        "usb" => "USB",
        "scsi" => "SCSI",
        "raid" => "RAID",
        _ => "",
    };
    if b.is_empty() {
        media.into()
    } else {
        format!("{media} ({b})")
    }
}

pub fn nic_kind_zh(kind: &str) -> &'static str {
    match kind {
        "ethernet" => "以太网",
        "wifi" => "Wi-Fi",
        "virtual" => "虚拟网卡",
        _ => "网络适配器",
    }
}
