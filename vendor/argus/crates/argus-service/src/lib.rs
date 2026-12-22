//! Local no-op stub for `argus-service` so `argus-app` compiles verbatim
//! without pulling in `reqwest`, `embed-resource`, or the privileged Windows
//! service (`ArgusPrivileged`).
//!
//! TaskMan runs as a standard user by default and offers on-demand UAC
//! relaunch as Administrator instead of installing a background LocalSystem
//! service.

use std::fmt;
use std::time::Duration;

use argus_core::collector::LocalNetworkState;
use argus_core::{ProcessRow, Snapshot};

/// Upper bound on sensor polling interval (mirrors upstream `sensors::MAX_SENSOR_POLL`).
pub const MAX_SENSOR_POLL: Duration = Duration::from_secs(30);

/// Placeholder failure type for per-process disk enrichment when unavailable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskUnavailable {
    Disabled,
}

impl fmt::Display for DiskUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("privileged service disabled in TaskMan")
    }
}

/// No-op process-rule runner stub.
pub struct RuleRunner;

impl RuleRunner {
    pub fn inactive() -> Self {
        Self
    }

    pub fn spawn(_elevated: bool) -> Self {
        Self
    }

    pub fn observe(&self, _processes: &[ProcessRow]) {}
}

/// No-op privileged per-process network enrichment client stub.
pub struct NetworkClient;

impl NetworkClient {
    pub fn spawn() -> Self {
        Self
    }

    pub fn local_decided(&self, _state: LocalNetworkState) {}

    pub fn enrich(&mut self, _snapshot: &mut Snapshot, _interval: Duration) {}

    pub fn take_startup_failure(&mut self) -> bool {
        false
    }
}

/// No-op privileged per-process disk enrichment client stub.
pub struct DiskClient;

impl DiskClient {
    pub fn spawn() -> Self {
        Self
    }

    pub fn new_failure(&mut self) -> Option<DiskUnavailable> {
        None
    }

    pub fn enrich(&mut self, _snapshot: &mut Snapshot, _interval: Duration) {}
}

/// No-op privileged kernel sensor enrichment client stub.
pub struct SensorClient;

impl SensorClient {
    pub fn spawn() -> Self {
        Self
    }

    pub fn disable(&mut self) {}

    pub fn enrich(
        &mut self,
        _snapshot: &mut Snapshot,
        _enabled: bool,
        _period: Duration,
        _stale_after: Duration,
    ) {
    }
}

/// Minimal installation-folder stub used only by `argus_app::installer`
/// (which TaskMan does not invoke).
pub mod folder {
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Place {
        Unsupported(&'static str),
        Local,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Contents {
        Missing,
        Secure,
        Ours,
        Shared,
    }

    #[derive(Debug, Clone)]
    pub struct Exposed {
        pub path: PathBuf,
        pub detail: String,
    }

    pub struct Assessment {
        pub place: Place,
        pub parent: Option<Exposed>,
        pub contents: Contents,
        pub detail: Option<String>,
    }

    impl Assessment {
        pub fn protected(&self) -> bool {
            false
        }

        pub fn root_protected(&self) -> bool {
            false
        }
    }

    #[derive(Debug, Clone, Copy)]
    pub struct Failure {
        pub stage: &'static str,
        pub code: u32,
    }

    pub fn program_files() -> Option<PathBuf> {
        None
    }

    pub fn assess(_dir: &Path) -> Result<Assessment, Failure> {
        Err(Failure {
            stage: "stub",
            code: 1,
        })
    }

    pub fn prepare(_dir: &Path, _log: &mut dyn FnMut(String)) -> Result<Assessment, Failure> {
        Err(Failure {
            stage: "stub",
            code: 1,
        })
    }
}
