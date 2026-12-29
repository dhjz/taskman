# TaskMan · 原生 Windows 任务管理器

> A lightweight, pure CPU-rendered native Windows Task Manager (~4.4 MB single binary, zero WebView2) built with Rust, CPUI 0.4.3, and the Argus backend.

**TaskMan** 是一款纯 CPU 渲染的原生 Windows 任务管理器（单文件约 4.4 MB，截图实测内存约 23 MB，无 WebView2、无浏览器运行时）。集进程分组管理、性能实时曲线、启动项统一管控、网络端口连接排查、文件占用解锁与系统集成于一体，支持浅色 / 深色 / 跟随系统主题、托盘常驻、自定义全局热键及接管 `Ctrl+Shift+Esc`。

- GitHub 仓库：<https://github.com/dhjz/taskman>
- Releases 下载：<https://github.com/dhjz/taskman/releases>
- 介绍页源码：[web/index.html](web/index.html)

## 界面预览

| 进程管理与本机配置 | 性能实时监控 |
| :---: | :---: |
| <img src="web/imgs/app1.jpg" width="420" alt="进程管理与本机配置"> | <img src="web/imgs/app2.jpg" width="420" alt="性能实时监控"> |

| 启动项统一管理 | 网络与端口连接 |
| :---: | :---: |
| <img src="web/imgs/app3.jpg" width="420" alt="启动项统一管理"> | <img src="web/imgs/app4.jpg" width="420" alt="网络与端口连接"> |

## 核心功能

- **进程管理与分组视图**：顶部汇总 CPU、内存、磁盘、网络、GPU 五大实时指标卡片；进程列表支持按名称 / PID / 路径实时搜索、排序以及「应用 / 后台进程」分组视图，支持一键结束任务、结束进程树、开关效率模式、打开文件位置、复制路径与 PID。
- **右侧硬件与详情面板**：默认展示本机配置概览（处理器型号/核数/功耗、内存容量/频率/插槽、磁盘型号/温度/盘符、显卡与显存、网络适配器与速率），可随时从顶栏一键展开或收起。
- **性能实时监控**：覆盖 CPU、内存、磁盘、网络与 GPU 设备，提供 60 秒实时折线图（含内核态浅线）、逻辑处理器逐核负载条，以及频率、功耗、L1/L2/L3 缓存、虚拟化、进程/线程/句柄数、正常运行时间等详细指标。
- **启动项统一管理**：集中展示注册表（当前用户 / 所有用户 / 32 位）、启动文件夹、计划任务与商店/MSIX 应用等全部启动项，清晰标注启用状态、来源、发布者与命令行，并自动高亮标红「文件缺失」项。
- **网络与端口连接**：实时列出 TCP / UDP / TCP6 / UDP6 连接与监听端口，支持按「全部 / TCP / UDP / 监听」筛选、按地址/端口/PID/进程名搜索与排序，快速定位端口占用。
- **快捷系统工具栏**：顶栏集中提供「直接打开系统服务（`services.msc`）」、「文件占用解锁 / 句柄查看器」、「运行新任务（cmd / 程序路径）」、「打开原生任务管理器（`taskmgr.exe`）」、「详情面板开关」与「主题切换」。
- **系统集成与托盘常驻**：
  - 支持关闭窗口最小化到托盘、静默启动到托盘；隐藏到托盘时自动暂停界面重绘。
  - 支持开机自动启动（读写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，无需管理员权限）。
  - 支持在设置中勾选接管 `Ctrl+Shift+Esc`，通过 IFEO 替代 Windows 系统原生任务管理器（单次管理员授权切换，取消勾选即刻恢复）。
  - 支持自定义全局唤醒快捷键（如 `Ctrl+Alt+T`、`Ctrl+Shift+F9`），一键切换显示 / 隐藏主窗口。
- **外观与刷新控制**：支持跟随系统 / 浅色 / 深色主题切换（零动画瞬时响应），支持 `0.5s` / `1s` / `2s` / `5s` 刷新频率切换与状态栏一键暂停/提权重启。

## 左侧「系统」快捷入口

左侧栏「系统」分组通过 `ShellExecuteW` 调用 Windows 自带的系统工具、控制面板项（`.cpl`）与 MMC 管理单元（`.msc`），以下均可在 `cmd` / `.bat` 或 `Win+R` 中直接运行：

| 入口 | `cmd` / `.bat` 命令 | 说明 |
| :--- | :--- | :--- |
| 系统服务 | `start "" services.msc` | MMC 管理单元 |
| 控制面板 | `start "" control.exe` | 控制面板主页 |
| 网络共享中心 | `start "" control.exe /name Microsoft.NetworkAndSharingCenter` | 控制面板项 |
| 环境变量 | `start "" SystemPropertiesAdvanced.exe` | 高级系统属性 |
| 注册表 | `start "" regedit.exe` | 注册表编辑器 |
| 本地组策略 | `start "" gpedit.msc` | 仅专业版 / 企业版默认自带 |
| 程序和功能 | `start "" control.exe appwiz.cpl` | 控制面板项（也可直接运行 `appwiz.cpl`） |
| 设备管理器 | `start "" devmgmt.msc` | MMC 管理单元 |
| 声音设置 | `start "" control.exe mmsys.cpl` | 经典声音控制面板（也可直接运行 `mmsys.cpl`） |
| 电源选项 | `start "" control.exe powercfg.cpl` | 控制面板项（也可直接运行 `powercfg.cpl`） |
| Hosts 文件 | `start "" notepad.exe "%SystemRoot%\System32\drivers\etc\hosts"` | 保存修改需管理员权限 |

## 配置与数据

TaskMan 采用便携设计，运行时偏好自动保存在程序同目录的 `data/config.json` 中，无需手动修改：

```json
{
  "theme": "system",
  "refresh_ms": 1000,
  "close_to_tray": true,
  "show_on_startup": true,
  "show_detail_panel": true,
  "detail_panel_width": 300,
  "group_processes": true,
  "global_hotkey": "",
  "confirm_kill": true,
  "proc_sort_col": 0,
  "proc_sort_desc": false,
  "startup_sort_col": 0,
  "startup_sort_desc": false,
  "conn_sort_col": 2,
  "conn_sort_desc": false,
  "conn_filter": "all"
}
```

- **开机自启**：以当前用户注册表 `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run` 为准。
- **替代原生任务管理器（IFEO）**：仅在设置面板主动开启时写入 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe`，取消勾选后立即删除恢复。
- **管理员权限**：普通用户即可直接使用大部分查看与管理功能；需要操作高权限系统进程、查看每进程网络流量或修改 `HKLM` 启动项时，可点击状态栏 / 托盘菜单 / 设置中的「以管理员身份重启」。

## 自己编译

需要 Rust toolchain（详见 [Cargo.toml](Cargo.toml)）。

```powershell
# Windows 本机构建脚本（交互菜单或直接传参）
.\build_task.bat       # 交互选择：0=调试运行，1=Release，2=打包 Zip，3=检查 Argus，4=测试
.\build_task.bat 1     # 构建 dist\TaskMan.exe
.\build_task.bat 2     # 构建并打包 dist\TaskMan.<version>.win_x64.zip + latest.json
cargo test             # 运行单元测试
```

## 目录结构

```text
taskman/
├── Cargo.toml / build.rs / build_task.bat
├── assets/                     应用图标资源
├── docs/                       实现计划与 Argus 同步清单
├── vendor/argus/               原样复用的 Argus 后端与视图逻辑
├── web/
│   ├── index.html              项目介绍页
│   └── imgs/                   界面截图（app1~app4.jpg）
└── src/
    ├── main.rs                 入口与窗口启动
    ├── app.rs                  主状态机与事件循环
    ├── config.rs               data/config.json 持久化与热键解析
    ├── model.rs / sampler.rs   数据模型与后台采样调度
    ├── format.rs / theme.rs    数值格式化与深浅主题配色
    ├── win.rs                  Win32：托盘、热键、开机自启、IFEO、提权、services.msc
    └── views/
        ├── topbar.rs           顶部导航栏、全局搜索与系统工具按钮
        ├── processes.rs        进程列表、分组视图与右键操作菜单
        ├── detail_panel.rs     右侧本机配置与详情面板
        ├── performance.rs      CPU / 内存 / 磁盘 / 网络 / GPU 性能曲线
        ├── startup.rs          启动项统一管理
        ├── connections.rs      网络与端口连接列表
        ├── modals.rs           运行新任务、文件占用解锁与确认弹窗
        ├── settings.rs         外观、刷新、系统集成与开源声明
        └── statusbar.rs        底部系统摘要、刷新控制与提权入口
```

## 开源协议与致谢

本项目遵循 **AGPL-3.0-or-later** 协议开源。

- [CPUI](https://github.com/DEEIX-AI/cpui)：基于 CPUI 0.4.3 纯 CPU 渲染 UI 框架构建界面。
- [Ray-lea/Argus](https://github.com/Ray-lea/Argus)：后端数据采集与视图逻辑模块原样复用自 `Ray-lea/Argus`（v0.9.2，commit `fe40cfc07918d2ac4351ac3c384fc4f2dafc2396`）。
