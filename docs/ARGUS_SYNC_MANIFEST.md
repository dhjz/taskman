# Argus 文件搬运与同步映射文档

> **上游仓库**：<https://github.com/Ray-lea/Argus>
> **上游协议**：`AGPL-3.0-or-later`
> **同步策略**：**整目录原样拷贝 `.rs` 源码（零改动）** + 最小 `Cargo.toml` 与 `argus-service` 空桩适配
> **关联文档**：[IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md)

---

## 1. 当前同步基准（Sync Baseline）

| 字段 | 值 |
| --- | --- |
| **当前同步的 Argus 版本** | `0.9.2` |
| **当前同步的 Commit SHA** | `fe40cfc07918d2ac4351ac3c384fc4f2dafc2396`（2026-12-21） |
| **最新 Commit 消息** | `chore: 翻译问题模板不再提供“新语言”选项` |
| **上次同步日期** | `2026-12-22` |
| **本地放置目录** | `D:\rust\workspace\TaskMan\vendor\argus\` |
| **`.rs` 源码是否允许本地修改** | **否（保持 100% 原封不动）**；所有适配均限制在 `vendor/argus/Cargo.toml` 与 `vendor/argus/crates/argus-service/` 空桩内。 |

---

## 2. 模块级搬运清单（已落地）

### 2.1 原样拷贝（100% 零改动）

| 上游路径 | 目标路径 | 规模（`.rs` + `.toml`） | 作用 | TaskMan 复用度（估算） |
| --- | --- | --- | --- | --- |
| `crates/argus-core/**` | `vendor/argus/crates/argus-core/**` | **274 files / 116,610 lines** | 系统数据采集、NT/Win32 接口、进程操作、连接、启动项、文件锁、硬件信息、传感器等 | ~70%–85% |
| `crates/argus-view-logic/**` | `vendor/argus/crates/argus-view-logic/**` | **45 files / 25,920 lines** | 无 GPUI/OS 依赖的纯展示逻辑（分组、排序、过滤、列定义、热力色、监控投影等） | ~60%–75% |
| `crates/argus-app/**` | `vendor/argus/crates/argus-app/**` | **40 files / 19,424 lines** | 应用编排、采样调度、配置、启动任务、端口边界等 | ~45%–60% |
| `locales/**` | `vendor/argus/locales/**` | **266 files**（14 种语言） | 被 `argus-core/src/i18n.rs` 与 `argus-view-logic/src/catalog.rs` 通过 `include_str!("../../../locales/...")` 编译期引用 | 必需资源 |
| `resources/app.json` | `vendor/argus/resources/app.json` | 1 file | 被 `argus-app/src/config.rs` 通过 `include_str!("../../../resources/app.json")` 编译期引用 | 必需资源 |
| `build-support/**` | `vendor/argus/build-support/**` | 3 files（`app-resource.rs`, `build-version.rs`, `windows-runtime.rs`） | 被 `argus-view-logic/build.rs` 与 `argus-app/build.rs` 通过 `../../build-support/windows-runtime.rs` 编译期引用 | 必需构建脚本 |
| `LICENSE` | `vendor/argus/LICENSE` | 1 file | 上游 `AGPL-3.0-or-later` 协议文本 | 合规必需 |
| `THIRD-PARTY-NOTICES.txt` | `vendor/argus/THIRD-PARTY-NOTICES.txt` | 1 file | 上游第三方声明 | 合规必需 |

> **合计原样搬运业务代码**：359 个 Rust/TOML 文件、**161,954 行**（对比完整 Argus 的 `argus-service` 37,788 行 + `src-gpui` 159,121 行 + `argus-update-signature` 461 行 + `vendor/gpui*` + `website/`，已剔除全部前端与特权服务负担）。
>
> **链接说明**：`argus-core` / `argus-view-logic` / `argus-app` 均保持原样保留在 `vendor/argus/crates/`。当前 `TaskMan/Cargo.toml` 直接链接 `argus-core`（数据采集与系统操作）和 `argus-view-logic`（`AppKeys` 进程分组聚合）；`argus-app` 仍随时可通过 `vendor/argus` 独立校验与按需启用。

### 2.2 明确不搬（Excluded）

| 上游路径 | 规模 | 排除原因 |
| --- | --- | --- |
| `crates/argus-service/**` | 93 files / 37,788 lines | 依赖 `reqwest`、`embed-resource` 与常驻 `LocalSystem` 服务；已由 2 文件 / 138 行的本地空桩替代（见第 4 节 `P-02`）。 |
| `crates/argus-update-signature/**` | 4 files / 461 lines | 不做内置自动更新与 ML-DSA-65 签名。 |
| `src-gpui/**` | 304 files / 159,121 lines | GPUI 前端与宿主；由 `TaskMan/src/` 基于 `cpui 0.4.3` 重写。 |
| `vendor/gpui/**`、`vendor/gpui_platform_windows/**`、`vendor/gpui_renderer_d3d11/**` | — | 上游 vendored GPUI 源码，不需要。 |
| `tools/**` | — | `window-probe` 与 `update-signer`，不需要。 |
| `website/**`、`docs/**`、`docs-en/**`、`scripts/**`、`packaging/**` | — | 官网、文档、发布脚本、安装包资源，不需要。 |

---

## 3. 三个原样 Crate 的 `src/` 模块清单

### 3.1 `crates/argus-core`（274 files / 116,610 lines）

- **外部依赖**：`arc-swap = "1.9.5"`, `log = "0.4.35"`, `miniz_oxide = "0.9.1"`, `serde = "1.0.230"`, `serde_json = "1.0.154"`, `png = "0.18.1"`, `windows = { workspace = true }`（`0.101.0`）。
- **源码模块**：
  `actions.rs`, `app_windows.rs`, `bounded_worker.rs`, `collector.rs`, `connections.rs`, `cpu.rs`, `cycles.rs`, `debugger.rs`, `details.rs`, `diagnostics/` + `diagnostics.rs`, `disk_process.rs`, `dump.rs`, `error.rs`, `filelock.rs`, `gpu_process.rs`, `handles.rs`, `hardware/`, `history/`, `i18n.rs`, `identity.rs`, `inspector/` + `inspector.rs`, `leaks/` + `leaks.rs`, `lib.rs`, `meta.rs`, `monitors.rs`, `net_process/` + `net_process.rs`, `nt.rs`, `os_message.rs`, `package.rs`, `paths.rs`, `pdh.rs`, `power.rs`, `privilege.rs`, `process/` + `process.rs`, `rules.rs`, `serde_intern.rs`, `services.rs`, `sessions.rs`, `signatures/` + `signatures.rs`, `standby.rs`, `startup/` + `startup.rs`, `system.rs`, `theme.rs`, `units.rs`, `util.rs`, `watch.rs`, `webview.rs`, `work_units/` + `work_units.rs`。
- **TaskMan 重点使用**：`collector`, `process`, `system`, `hardware`, `actions`, `filelock`, `handles`, `connections`, `startup`, `disk_process`, `net_process`, `gpu_process`, `power`, `privilege`, `signatures`, `app_windows`, `work_units`, `debugger`, `i18n`。
- **保留但不调用**：`history/`, `services.rs`, `leaks/`, `dump.rs`, `watch.rs`, `rules.rs`。

### 3.2 `crates/argus-view-logic`（45 files / 25,920 lines）

- **外部依赖**：`argus-core`, `serde = "1"`, `serde_json = "1"`, `log = "0.4"`, `time = "0.3"`。
- **源码模块**：
  `catalog.rs`, `collation.rs`, `columns.rs`, `disk_health_sheet.rs`, `featured.rs`, `fonts.rs`, `gpu_usage.rs`, `heat.rs`, `history_series.rs`, `inspector.rs`, `lib.rs`, `model/` + `model.rs`, `monitor_projection.rs`, `name_marks.rs`, `page.rs`, `prefs.rs`, `rate_scale.rs`, `reading_card.rs`, `regional.rs`, `search_fold.rs`, `section_search.rs`, `selection.rs`, `sensor_gap.rs`, `signatures.rs`, `taskbar_layout/` + `taskbar_layout.rs`, `treemap/` + `treemap.rs`, `type_ahead.rs`, `units.rs`, `update_notice.rs`, `value_format.rs`, `views.rs`, `visibility.rs`。
- **TaskMan 重点使用**：`model`, `columns`, `collation`, `heat`, `gpu_usage`, `monitor_projection`, `rate_scale`, `regional`, `search_fold`, `section_search`, `selection`, `value_format`, `units`, `signatures`, `views`, `visibility`, `catalog`。
- **保留但不调用**：`history_series.rs`, `taskbar_layout/`, `treemap/`, `update_notice.rs`。

### 3.3 `crates/argus-app`（40 files / 19,424 lines）

- **外部依赖**：`argus-core`, `argus-service`（**由本地空桩满足，见 `P-02`**）, `anyhow = "1"`, `serde = "1"`, `serde_json = "1"`, `log = "0.4"`, `sha2 = "0.11.1"`, `time = "0.3"`, `zeroize = "1.9"`, `windows = { workspace = true }`。
- **源码模块**：
  `automation/` + `automation.rs`, `channel.rs`, `commands.rs`, `config.rs`, `desktop_identity.rs`, `explorer/` + `explorer.rs`, `installer.rs`, `installing.rs`, `lib.rs`, `ports.rs`, `preferences.rs`, `read_marker.rs`, `reveal.rs`, `sampler/` + `sampler.rs`, `settings/` + `settings.rs`, `staging.rs`, `tasks/` + `tasks.rs`。
- **仅两处引用 `argus_service`**：
  - `src/sampler.rs`：`DiskClient`, `NetworkClient`, `RuleRunner`, `SensorClient`, `MAX_SENSOR_POLL`
  - `src/installer.rs`：`folder::{Assessment, Contents, Place, assess, prepare, program_files}`

---

## 4. 本地适配 / 补丁登记表（零 `.rs` 上游改动）

| 编号 | 文件路径 | 改动类型 | 原因 | 同步升级时处理方式 |
| --- | --- | --- | --- | --- |
| **P-01** | `vendor/argus/Cargo.toml` | 新增最小 workspace 清单 | 替代上游根 `Cargo.toml`，提供 `[workspace.package]` 与 `[workspace.dependencies]`（`windows = "0.101.0"` 完整特性） | 对比上游根 `Cargo.toml` 同步版本号与 `windows` features |
| **P-02** | `vendor/argus/crates/argus-service/{Cargo.toml, src/lib.rs}` | 本地空桩（2 files / ~138 lines） | `argus-app` 在 Windows 下硬依赖 `argus-service`；空桩避免引入 `reqwest`、`embed-resource` 与 37,788 行特权服务代码，同时保持 `argus-app` 的 `.rs` 源码 **100% 零改动** | 若上游修改了 `DiskClient` / `NetworkClient` / `RuleRunner` / `SensorClient` / `folder` 签名，按编译报错同步更新 `argus-service/src/lib.rs` |

> **关键开发提醒（Phase 2/3）**：因为 `argus-service` 是空桩，直接走 `argus_app::sampler` 时，`sensors` / `network` / `disk` 这 3 个服务侧 enrichment 是 no-op。**好消息**是 `argus-core` 本身包含本地采集能力（`disk_process`、`net_process`、`gpu_process`、`power`、`hardware` 等），Phase 2/3 在 TaskMan 自己的采样层里，可在管理员权限下按需直接调用 `argus-core` 本地接口补齐每进程 IO/网络与可用传感器数据，无需启动任何后台服务。

---

## 5. Argus 同步升级 SOP（操作手册）

### Step 1：拉取新版 Argus 源码（使用本地代理）
```powershell
$ARGUS_NEW = "C:\path\to\argus-upstream"
git -c http.proxy=http://127.0.0.1:10809 -c https.proxy=http://127.0.0.1:10809 clone --depth 1 https://github.com/Ray-lea/Argus.git $ARGUS_NEW
git -C $ARGUS_NEW log -1 --format="%H %cs %s"
```

### Step 2：整目录覆盖三个 crate 与编译期资源
```powershell
$dst = "D:\rust\workspace\TaskMan\vendor\argus"
foreach ($c in @("argus-core", "argus-view-logic", "argus-app")) {
    Remove-Item -Recurse -Force "$dst\crates\$c" -ErrorAction SilentlyContinue
    Copy-Item -Recurse "$ARGUS_NEW\crates\$c" "$dst\crates\$c"
}
Remove-Item -Recurse -Force "$dst\locales" -ErrorAction SilentlyContinue
Copy-Item -Recurse "$ARGUS_NEW\locales" "$dst\locales"
Remove-Item -Recurse -Force "$dst\build-support" -ErrorAction SilentlyContinue
Copy-Item -Recurse "$ARGUS_NEW\build-support" "$dst\build-support"
Copy-Item -Force "$ARGUS_NEW\resources\app.json" "$dst\resources\app.json"
Copy-Item -Force "$ARGUS_NEW\LICENSE" "$dst\LICENSE"
Copy-Item -Force "$ARGUS_NEW\THIRD-PARTY-NOTICES.txt" "$dst\THIRD-PARTY-NOTICES.txt"
```

### Step 3：核对 `vendor/argus/Cargo.toml` 与空桩
1. 对比 `$ARGUS_NEW\Cargo.toml` 更新 `[workspace.package]` 和 `[workspace.dependencies]`。
2. 运行：
   ```powershell
   Set-Location D:\rust\workspace\TaskMan\vendor\argus
   cargo check -p argus-core -p argus-view-logic -p argus-app
   ```
3. 若报 `argus_service` 签名变更，只更新 `vendor/argus/crates/argus-service/src/lib.rs`。

### Step 4：更新 `TaskMan/src/` 并回填本文档
- 适配 `TaskMan/src/` 中受上游 API 变更影响的调用点。
- 重新统计文件数与行数，更新第 1、2、3 节并在第 6 节追加日志。

---

## 6. 同步历史日志

| 日期 | 上游版本 / Commit | 变更摘要 |
| --- | --- | --- |
| 2026-12-22 | `0.9.2` / `fe40cfc07918d2ac4351ac3c384fc4f2dafc2396` | 首次搬运 `argus-core`、`argus-view-logic`、`argus-app`（共 359 文件 / 161,954 行，`.rs` 零改动）+ `locales/`（266 文件）+ `build-support/`（3 文件）+ `resources/app.json` + `LICENSE` + `THIRD-PARTY-NOTICES.txt`；建立 `argus-service` 空桩（2 文件 / 138 行）。**已通过 `cargo check -p argus-core -p argus-view-logic -p argus-app`（零错误、零警告）。** |
