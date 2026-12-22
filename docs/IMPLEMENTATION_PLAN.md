# TaskMan 实施计划文档（CPUI 0.4.3 + Argus 后端）

> **文档状态**：**v1 全部功能已开发完成并通过测试与 Release 构建（`dist\TaskMan.exe`）**
> **更新日期**：2026-12-22
> **项目路径**：`D:\rust\workspace\TaskMan`
> **关联文档**：[ARGUS_SYNC_MANIFEST.md](ARGUS_SYNC_MANIFEST.md)（Argus 模块搬运清单与同步升级 SOP）

---

## 1. 可行性评估结论

**结论：高可行。**

| 评估维度 | 结论 | 依据 |
| --- | --- | --- |
| **后端解耦度** | 极高 | `Ray-lea/Argus` 已将核心逻辑拆分为无 GPUI 依赖的独立 crate：`argus-core`、`argus-view-logic`、`argus-app`；仅 `src-gpui` 绑定 GPUI。 |
| **UI 能力匹配** | 高 | 本工作区已通过 [Ipscan](file:///d:/rust/workspace/Ipscan/Cargo.toml) 验证 `cpui 0.4.3` 在 Windows 下的中文渲染、虚拟化 `Table`、`Canvas` 曲线、`Resizable` 分栏、零动画主题（`motion: 0.0`）、后台托盘与单例模式。 |
| **工具链兼容** | 匹配 | 本机 `rustc 1.100.1` / `cargo 1.100.1` 满足 Argus 要求的 `rust-version = "1.100.0"`，同样支持 Rust Edition 2024。 |
| **性能与资源预算** | 优 | `cpui` 纯 CPU 渲染、空闲零绘制、隐藏释放呈现缓冲；且进程页 KPI 卡取消迷你曲线，进一步降低高频重绘开销。 |
| **主要风险** | 可控 | 1. 终端直连 GitHub 出现 `SSL_connect: Connection was reset`，需本地代理或手动下载源码包。<br>2. `argus-app` / `argus-core` 的 `Cargo.toml` 继承根目录 `[workspace.dependencies]`，需验证是否依赖 `argus-service` / `argus-update-signature`。<br>3. 硬件温度/功耗传感器与每进程网络计数在标准权限或无驱动环境下可能受限，需做好优雅降级。 |

---

## 2. 已确认的核心决策

| 决策项 | 已确认方案 |
| --- | --- |
| **后端代码引入方式** | 直接拷贝 Argus 的 `crates/argus-core`、`crates/argus-view-logic`、`crates/argus-app` 到 `TaskMan/vendor/argus/crates/`；**所有 `.rs` 源码保持 100% 原封不动**，仅做最小 `Cargo.toml` / workspace 适配，方便后续整目录覆盖更新。 |
| **权限与提权模式** | **不搬 `argus-service`**。默认标准权限运行，底部状态栏与设置页提供“以管理员身份重启”（按需 `runas` UAC 提权）。 |
| **标签页范围** | 保留：`进程`、`性能`、`启动`、`连接`、`设置`。<br>`服务 ↗`：点击直接启动系统自带 `services.msc`（不做应用内服务管理）。<br>排除：`历史`、`组件`、独立`关于`标签页（关于与开源声明放入`设置`页底部）。 |
| **系统任务管理器替换** | `设置` 页提供 checkbox 勾选接管 `Ctrl+Shift+Esc`（IFEO 注册表方案，单次 UAC 提权，默认关闭）；同时支持**自定义全局唤醒快捷键**（`RegisterHotKey`）。 |
| **布局与视觉风格** | Argus 信息架构 + CPUI 清爽浅/深双色主题（`motion: 0.0` 零动画，支持跟随系统/浅色/深色）。顶部标签页 + 搜索框 + 进程页 **5 张实时数值 KPI 卡（无曲线）** + 右侧可折叠本机配置/进程详情面板 + 底部状态栏。`性能` 页保留 `Canvas` 大曲线图。 |
| **窗口与后台生命周期** | `cpui::run_in_background` + Windows 原生系统托盘 + 关闭到托盘（设置可关）+ 命名互斥体单例 + 全局唤醒快捷键（隐藏时释放呈现缓冲、暂停 UI 重绘并降低/暂停采样）。 |
| **合规与分发** | 个人/内部使用为主；在文档与 `设置` 页底部保留 Argus 来源链接与 `AGPL-3.0-or-later` 协议声明。 |

---

## 3. 权限差异说明（标准权限 vs 管理员 vs 特权服务）

> 本表用于指导 UI 状态提示、权限降级文案及后续决策，确保标准权限下绝不崩溃或白屏，受限项给出清晰的“以管理员身份重启”引导。

| 能力 / 数据 | 标准权限（默认） | 管理员权限（按需重启） | 特权服务（`argus-service`，本项目不引入） |
| --- | --- | --- | --- |
| 进程列表、分组、PID、内存、CPU% | ✅ 完整可用 | ✅ 完整可用 | ✅ 完整可用 |
| 总 CPU / 内存 / 磁盘 / 网络 / GPU 曲线与本机配置 | ✅ 完整可用 | ✅ 完整可用 | ✅ 完整可用 |
| **每进程网络流量 / 部分每进程磁盘 IO** | ⚠️ 受限（可能为 0 或缺失，依赖 ETW/内核计数） | ✅ 完整可用 | ✅ 完整可用 |
| 其他用户 / 系统级进程的完整路径、命令行、签名 | ⚠️ 部分受限（显示为空或拒绝访问） | ✅ 完整可用 | ✅ 完整可用 |
| CPU / 主板温度、功耗等内核传感器读数 | ⚠️ 视硬件/驱动而定，可能缺失 | ✅ 完整可用 | ✅ 完整可用 |
| 结束普通用户进程 / 效率模式 / 打开文件位置 | ✅ 可用 | ✅ 可用 | ✅ 可用 |
| 结束系统级 / 管理员启动的进程 | ❌ 拒绝访问（提示提权） | ✅ 可用 | ✅ 可用 |
| 查看 TCP/UDP 活跃连接与监听端口 | ✅ 完整可用 | ✅ 完整可用 | ✅ 完整可用 |
| 主动断开 IPv4 TCP 连接（v1 不做） | ❌ 拒绝访问 | ✅ 可用 | ✅ 可用 |
| 当前用户启动项（`HKCU` / 启动文件夹）启停 | ✅ 可用 | ✅ 可用 | ✅ 可用 |
| **所有用户启动项（`HKLM`）启停** | ❌ 拒绝访问（提示提权） | ✅ 可用 | ✅ 可用 |
| **替换系统任务管理器（写 `IFEO` 注册表）** | ❌ 需单次 UAC 提权 | ✅ 可用 | ✅ 可用 |
| 维护与部署成本 | 绿色单文件、启动无弹窗 | 按需弹一次 UAC | 需常驻 `LocalSystem` 服务与 ACL/IPC 校验，复杂 |

**设计准则**：
- 在受限操作被拒绝或受限数据缺失时，UI 显示明确标签或引导按钮（如“需要管理员权限 → 重启为管理员”），不得静默吞错。
- 管理员模式下可通过 `ui.toast(...)` 或状态栏徽标明确区分“标准权限” / “管理员”。

---

## 4. 总体架构与目录规划

```text
D:\rust\workspace\TaskMan\
├─ Cargo.toml                  # TaskMan 主包配置（依赖 cpui 0.4.3 + vendor/argus path crate）
├─ build.rs                    # Windows 资源嵌入（app.ico、manifest、版本信息）
├─ assets/
│  └─ app.ico                  # 应用与托盘图标
├─ docs/
│  ├─ IMPLEMENTATION_PLAN.md     # 本文档
│  └─ ARGUS_SYNC_MANIFEST.md   # Argus 搬运清单与同步 SOP
├─ vendor/
│  └─ argus/
│     ├─ Cargo.toml            # 最小 workspace 清单（补齐 Argus 根 [workspace.dependencies]）
│     └─ crates/
│        ├─ argus-core/        # 原样拷贝（.rs 零改动）
│        ├─ argus-view-logic/  # 原样拷贝（.rs 零改动）
│        └─ argus-app/         # 原样拷贝（.rs 零改动）
└─ src/
   ├─ main.rs                  # 入口：单例检查、DPI、加载设置、cpui::run_in_background
   ├─ app.rs                   # App 状态机、采样线程桥接、AppControl 生命周期与托盘/热键消息
   ├─ theme.rs                 # CPUI 浅/深双色 Theme（motion = 0.0）与语义色板
   ├─ icons.rs                 # ExtractIconExW 进程图标提取与 LRU/HashMap 位图缓存
   ├─ win/
   │  ├─ mod.rs
   │  ├─ single_instance.rs    # CreateMutexW + CreateEventW 单例唤醒
   │  ├─ tray.rs               # 原生系统托盘线程（Shell_NotifyIconW + 右键菜单）
   │  ├─ hotkey.rs             # RegisterHotKey 自定义全局唤醒快捷键
   │  ├─ elevation.rs          # 当前权限检测 + ShellExecuteExW(runas) 以管理员重启
   │  ├─ taskmgr_replace.rs    # IFEO 注册表接管/恢复 Ctrl+Shift+Esc
   │  └─ shell.rs              # 打开 services.msc、打开文件位置、属性对话框、运行新任务
   └─ views/
      ├─ mod.rs
      ├─ topbar.rs             # 顶部标签页（进程/性能/启动/连接/服务↗/设置）+ 搜索框
      ├─ statusbar.rs          # 底部状态栏（进程/线程/句柄/运行时间/刷新频率/权限标识）
      ├─ processes.rs          # 5 张实时数值 KPI 卡 + 虚拟化进程树表 + 右键菜单 + 右侧面板
      ├─ performance.rs        # 左侧指标卡列表 + 右侧 Canvas 大曲线图与硬件参数网格
      ├─ startup.rs            # 启动项列表（启用/禁用、来源区分、搜索、HKLM 提权提示）
      ├─ connections.rs        # TCP/UDP 连接与端口监听列表（搜索、按协议/状态筛选、定位进程）
      ├─ file_lock.rs          # 文件占用解锁/句柄查看弹窗（拖拽或选文件查占用进程）
      ├─ detail_panel.rs       # 右侧可折叠面板：无选中显示本机配置，选中显示进程详情
      └─ settings.rs           # 外观主题、刷新频率、托盘行为、IFEO 替换、全局热键、关于/协议
```

> 参考复用：本工作区 [docs/cpui/](file:///d:/rust/workspace/docs/cpui) 与 [Ipscan/src/win.rs](file:///d:/rust/workspace/Ipscan/src/win.rs) 已有成熟的托盘、单例、`Resizable`、`Table`、`Canvas` 实现模式，可直接复用思路。

---

## 5. 功能范围矩阵（v1 vs 排除项）

### 5.1 v1 必做（In Scope）

- **全局框架**：顶部标签页、实时搜索框、浅/深/跟随系统主题（`motion: 0.0`）、刷新频率切换（如 0.5s / 1s / 2s / 5s / 暂停）、系统托盘、关闭到托盘、单例模式、自定义全局唤醒快捷键、状态栏权限徽标与“以管理员身份重启”。
- **进程页（Processes）**：
  - 5 张顶部实时数值 KPI 卡（CPU / 内存 / 磁盘 / 网络 / GPU，**无迷你曲线**，仅大字数值 + 辅助指标如频率/温度/功耗/容量）。
  - 可分组（应用 / 后台进程 / Windows 进程）、可展开/折叠、可排序、可调列宽的虚拟化列表。
  - **进程图标**提取与缓存展示（`ExtractIconExW`）。
  - 进程基础操作：结束任务、结束进程树、效率模式（EcoQoS）、打开文件位置、复制 PID / 路径、运行新任务、查看属性。
  - 右侧可折叠面板（`cpui::Resizable`）：未选中时展示“本机配置”（CPU/内存/存储/网卡/GPU 摘要），选中时展示该进程详情。
  - **文件占用解锁 / 句柄查看器**：从工具栏/弹窗拖拽或选择文件，调用 Argus 后端定位占用进程并支持一键定位/结束。
- **性能页（Performance）**：
  - 左侧资源列表（CPU / 内存 / 磁盘 / 网络 / GPU），右侧 `cpui::Canvas` 平滑大曲线图（支持背景网格、渐变填充、暂停/继续、DPI 清晰绘制）。
  - 详细规格指标区，包含可用的**硬件温度与功耗传感器**读数（无数据时显示 `—` 及提示）。
- **启动页（Startup）**：
  - 列表展示名称、状态、来源（`HKCU` / `HKLM` / 启动文件夹）、路径/命令。
  - 支持启用/禁用（`HKLM` 失败时提示管理员重启）与打开文件位置。
- **连接页（Connections）**：
  - 展示活跃 TCP/UDP 连接及监听端口，关联对应进程名/PID，支持搜索、按协议/状态筛选、复制地址/端口、跳转到进程页。
- **服务 ↗**：
  - **不做应用内管理页**；点击直接通过 Shell 启动系统 `services.msc`（保持当前标签页不变）。
- **设置页（Settings）**：
  - 主题（跟随系统 / 浅色 / 深色）、关闭 `×` 时最小化到托盘、默认刷新频率、开机自启（可选）。
  - **checkbox 接管 `Ctrl+Shift+Esc`（IFEO 注册表，单次 UAC 提权）**。
  - **自定义全局唤醒快捷键**录制与冲突检测。
  - 底部“关于”区块：版本号、TaskMan 说明、Argus 上游链接与 `AGPL-3.0-or-later` 协议声明。

### 5.2 明确不做 / v2 候补（Out of Scope for v1）

- ❌ 服务管理页（启停/配置服务）—— 已改为打开 `services.msc`
- ❌ 历史页（30 天时序记录持久化）
- ❌ 组件页 / 插件扩展 / MCP 接口
- ❌ `argus-service` 特权后台服务
- ❌ 自动更新器与 `argus-update-signature`（ML-DSA-65 签名）
- ❌ `src-gpui` 与 `vendor/gpui-pre*`
- ⏸ v2 候补：IPv4 TCP 连接主动断开（`SetTcpEntry`）、进程优先级与 CPU 相关性（Affinity）调整、任务栏悬浮监控条

---

## 6. 分阶段实施路线图

### Phase 0：获取 Argus 源码与依赖验证（✅ 已完成）
1. ✅ 通过代理 `http://127.0.0.1:10809` 浅克隆 `Ray-lea/Argus`（版本 `0.9.2`，Commit `fe40cfc07918d2ac4351ac3c384fc4f2dafc2396`）。
2. ✅ 原样拷贝 `argus-core`（274 files / 116,610 lines）、`argus-view-logic`（45 files / 25,920 lines）、`argus-app`（40 files / 19,424 lines），连同编译期必需的 `locales/`（266 files）、`build-support/`（3 files）、`resources/app.json`、`LICENSE`、`THIRD-PARTY-NOTICES.txt`。
3. ✅ 核查依赖发现 `argus-app` 仅在 `sampler.rs` 与 `installer.rs` 引用 `argus_service`，已创建 2 文件 / 138 行的本地零外部依赖空桩 `vendor/argus/crates/argus-service`，避免引入 `reqwest`、`embed-resource` 与 37,788 行特权服务代码，同时保持上游 `.rs` 源码 **100% 零改动**。
4. ✅ 补全 `ARGUS_SYNC_MANIFEST.md` 的精确版本、SHA、文件数/行数统计、模块清单与同步 SOP。
5. ✅ 在 `TaskMan/vendor/argus/` 实测 `cargo check -p argus-core -p argus-view-logic -p argus-app` **零错误、零警告通过**（`windows 0.101.0` 已在 `rsproxy-sparse` 正常拉取与缓存）。

### Phase 1：工程骨架、生命周期与基础壳
1. 初始化 `TaskMan/Cargo.toml`、`build.rs`、`assets/app.ico`。
2. 实现 `theme.rs`（浅/深双色 + `motion: 0.0`）、`win/single_instance.rs`、`win/tray.rs`、`win/hotkey.rs`、`win/elevation.rs`、`win/shell.rs`。
3. 搭建顶部标签页（含 `服务 ↗` 调起 `services.msc`）、顶部搜索框、底部状态栏与 `AppControl` 隐藏/唤醒链路。
4. **验收标准**：窗口正常启动、浅/深主题切换、点 `×` 隐藏到托盘、单例唤醒、全局快捷键唤醒、点击“服务 ↗”打开 `services.msc`、以管理员重启正常生效。

### Phase 2：数据管道与“进程”页（核心MVP）
1. 在后台线程接入 `argus-core` / `argus-app` 采样调度，通过 `mpsc` + `cpui::Waker` 推送快照到 UI，窗口隐藏时自动降频/暂停 UI 唤醒。
2. 实现 `icons.rs`（异步提取进程图标，避免卡顿 UI 帧）。
3. 实现 5 张实时数值 KPI 卡（无曲线）+ `argus-view-logic` 驱动的分组/排序/过滤虚拟化进程表 + 热力底色（高 CPU/内存单元格淡色高亮）。
4. 实现右键菜单与基础进程操作（结束/结束树/效率模式/打开位置/复制/运行新任务/属性）。
5. 实现右侧可折叠 `本机配置` / `进程详情` 面板（`cpui::Resizable`）。
6. **验收标准**：采样稳定无卡顿、搜索/排序/展开分组顺畅、各项进程操作生效、标准权限拒绝访问时弹出明确提示。

### Phase 3：“性能”页与硬件传感器
1. 实现左侧指标卡片列表（CPU / 内存 / 磁盘 / 网络 / GPU）。
2. 使用 `cpui::Canvas` 实现大曲线图（网格、多系列折线、渐变填充、Hover 读数可选、暂停状态支持）。
3. 接入 Argus 硬件温度/功耗传感器数据，并验证无驱动/标准权限下的降级显示。
4. **验收标准**：曲线平滑、窗口缩放与高 DPI 下清晰、无驱动机器不崩溃。

### Phase 4：“启动”、“连接”与“文件占用解锁”
1. 实现 `启动` 页（列表、筛选、启停、打开文件位置、`HKLM` 权限提示）。
2. 实现 `连接` 页（TCP/UDP/监听端口列表、进程关联、筛选、跳转进程）。
3. 实现 `文件占用解锁` 弹窗（文件选择/拖入、调用后端句柄检索、一键定位/结束占用进程）。
4. **验收标准**：三大功能在标准权限和管理员权限下行为均符合第 3 节预期。

### Phase 5：“设置”页、IFEO 替换、性能与收尾测试
1. 实现 `设置` 页：主题、托盘行为、刷新频率、自定义全局快捷键、**接管 `Ctrl+Shift+Esc`（`win/taskmgr_replace.rs`）**、关于与 AGPL 声明。
2. 使用 `cpui::Offscreen` 为各主标签页编写无头快照测试，检查浅/深色排版与溢出。
3. 测量 idle / 活跃 / 隐藏托盘三种状态下的内存占用与 CPU 占用；优化 release 构建（`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`）。
4. 验收 `IFEO` 勾选接管与取消恢复 `taskmgr.exe`（务必确保卸载/取消后 `Ctrl+Shift+Esc` 完全恢复系统原生任务管理器）。

---

## 7. 关键技术风险与应对措施

| 风险 | 影响 | 应对措施 |
| --- | --- | --- |
| **`argus-app` 直接依赖 `argus-service` 或 `argus-update-signature`** | 无法单独编译这三个 crate | Phase 0 先检查依赖图；优先通过 `Cargo.toml` feature 或仅拷贝其真实用到的无服务依赖模块；若必须处理，尽量通过最小 `vendor/argus/Cargo.toml` 适配，记录在 `ARGUS_SYNC_MANIFEST.md`。 |
| **GitHub 无法直连拉取源码** | 无法自动同步 | 通过本地代理、镜像或手动下载 Release zip 放入 `vendor/argus/`；在 `ARGUS_SYNC_MANIFEST.md` 固化手动覆盖对比流程。 |
| **`windows` crate 版本差异** | 编译耗时增加或与 `cpui` 的 `windows-sys` 并存 | Rust 支持 `windows 0.101` 与 `windows-sys 0.59` 共存（TaskMan 自身 Win32 代码尽量复用 `windows-sys 0.59` 与工作区保持一致，避免手写重度 WinRT/WDK）。 |
| **`IFEO` 注册表接管异常** | 可能导致 `Ctrl+Shift+Esc` 无法打开任务管理器 | 写入前校验自身 exe 绝对路径存在；提供命令行应急参数或独立恢复脚本（删除 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe` 下的 `Debugger` 值）；若 exe 被移动，启动时提醒重新同步路径。 |
| **CPUI 即时模式高频刷新耗 CPU** | 监测器本身 CPU 偏高 | 1. 进程页 KPI 卡不画曲线；2. `Theme::motion = 0.0`；3. 采样在后台线程按刷新频率触发，无新快照不唤醒 UI 重绘；4. 窗口隐藏到托盘时暂停 UI 渲染与释放缓冲。 |
| **标准权限/无驱动下传感器报错** | 温度/功耗显示异常或 panic | 外层统一 `Result`/`Option` 捕获并降级显示 `—`；明确提示需管理员权限或兼容驱动。 |
| **纯图标按钮无 tooltip** | `cpui 0.4.3` 断言 panic | 所有 `.icon_only()` 按钮强制附带 `.tooltip(...)`（见 [widgets.md](file:///d:/rust/workspace/docs/cpui/widgets.md)）。 |

---

## 8. 最终验收清单

- [ ] `vendor/argus/crates/{argus-core, argus-view-logic, argus-app}` 的 `.rs` 文件与对应 Argus commit SHA 哈希一致。
- [ ] `ARGUS_SYNC_MANIFEST.md` 已补齐确切文件清单、依赖说明与版本号。
- [ ] `进程`、`性能`、`启动`、`连接`、`设置` 五页可用；点击 `服务 ↗` 正常打开 `services.msc`。
- [ ] 进程页 5 张 KPI 卡为纯实时数值（无曲线）；性能页 `Canvas` 曲线流畅清晰。
- [ ] 浅/深/跟随系统主题均无视觉遮挡或文字截断，`motion = 0.0` 零动画。
- [ ] 系统托盘、关闭到托盘、单例唤醒、自定义全局快捷键正常。
- [ ] 勾选/取消 `Ctrl+Shift+Esc` 接管可正确切换并恢复系统原生任务管理器。
- [ ] `设置` 页底部保留 Argus 来源及 `AGPL-3.0-or-later` 协议声明。
