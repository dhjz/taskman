use std::sync::Arc;

use argus_core::filelock::LockReport;
use argus_core::identity::ProcessBirthMs;
use argus_core::ProcessRow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Processes,
    Performance,
    Startup,
    Connections,
    Settings,
    JumpList,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PerfDevice {
    #[default]
    Cpu,
    Memory,
    Disk(usize),
    Nic(usize),
    Gpu(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessGroupKind {
    Apps,
    Background,
    Windows,
}

impl ProcessGroupKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Apps => "应用",
            Self::Background => "后台进程",
            Self::Windows => "Windows 进程",
        }
    }
}

#[derive(Debug, Clone)]
pub enum ProcessDisplayRow {
    SectionHeader {
        kind: ProcessGroupKind,
        count: usize,
        cpu: f32,
        mem: u64,
        disk: u64,
        net: u64,
        gpu: f32,
    },
    GroupParent {
        group_key: String,
        display_name: String,
        count: usize,
        expanded: bool,
        representative: Arc<ProcessRow>,
        cpu: f32,
        mem: u64,
        disk_read: u64,
        disk_write: u64,
        net: u64,
        gpu: f32,
        any_efficiency: bool,
        any_suspended: bool,
    },
    Process {
        row: Arc<ProcessRow>,
        indent: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnProtoFilter {
    #[default]
    All,
    Tcp,
    Udp,
    Listen,
}

#[derive(Debug, Clone)]
pub struct PendingKill {
    pub pid: u32,
    pub create_time: ProcessBirthMs,
    pub name: String,
    pub tree: bool,
}

#[derive(Debug, Default)]
pub struct FileLockState {
    pub path_input: String,
    pub busy: bool,
    pub report: Option<LockReport>,
    pub error: Option<String>,
}

#[derive(Debug, Default)]
pub struct RunTaskState {
    pub command: String,
    pub as_admin: bool,
}
