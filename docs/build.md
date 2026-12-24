# 听澜构建与验证

[项目首页](../README.md) · [使用指南](guide.md) · [打包速查](packaging.md) · [源码地图](../sourcemap/INDEX.md)

以下命令在含有 [Cargo.toml](../Cargo.toml) 的项目根目录运行。按需要选择相应章节。开发启动、界面验收、打包分别有独立入口。

## 开发菜单与隔离验收

Windows 下的 `windows-qa`、`windows-release-qa` 和 `check` 在独立的 Win32 桌面中执行。每次创建新桌面，校验成功才启动任务，退出后回收本次进程和桌面。不会切换当前输入桌面。需要 PowerShell 7.4+ 和创建桌面的权限，隔离失败时停止。日志写入 `target/qa/check-*/desktop.log`，截图位置见日志。直接运行 `scripts/check/` 下的 Windows 验收脚本也使用独立桌面。手动启动的 `dev` 和 `sandbox` 会在当前桌面显示窗口，后者只隔离数据。

独立桌面不启动资源管理器。托盘菜单可以在测试窗口中绘制，系统托盘图标的显示和清理需在有桌面外壳的环境另验。日志可能包含托盘图标清理提示。

在仓库根目录执行 `.\scripts\dev.ps1` 或 `node scripts/dev.mjs`。菜单使用 Node.js 20 及以上，在 Windows 中按 1 再按回车启动开发版，日常启动使用系统自带的 Windows PowerShell 5.1。自动验收和打包需要 PowerShell 7.4 及以上。用 ↑ ↓ 或行首快捷键定位，按 Enter 执行，P 预览，Q 或 Esc 退出。交互模式出错会保留提示，按回车关闭。没有交互终端且未指定命令时只列命令。

```powershell
.\scripts\dev.ps1 -List
.\scripts\dev.ps1 -Action dev
.\scripts\dev.ps1 -Build    # 直接编译并启动，跳过菜单
.\scripts\dev.ps1 windows-qa -Plan
node scripts/dev.mjs linux-qa --plan
node scripts/dev/test.mjs
```

| 命令 | 数据与行为 |
| --- | --- |
| `dev` | 增量编译，使用 `WAVELEAF_DATA` 或 `local/dev-data/`。 |
| `sandbox` | 当前桌面开窗，固定使用 `local/sandbox/`，保留复现现场。 |
| `-Music <目录>` | 在 PowerShell 开发入口追加自己的音频目录，例如 `.\scripts\dev.ps1 -Music D:\Audio`。界面验收默认生成三份静音 PCM 数据和定时文本。 |
| `check` | 检查资源和地图，运行格式检查、工作区测试与 Clippy。 |
| `windows-qa` | 每轮新建 `target/qa/check-…/`。使用 qa 功能编译，检查安装向导和主界面，保留 PNG 截图。 |
| `windows-release-qa` | 使用本机可信的完整 `dist/` 和对应构建目录，先核对源码与文件摘要，再隔离运行。解压正式便携版，检查最小化、最大化、还原和关闭。扫描静音样本，验证音量滚轮、静音和恢复、桌面歌词显隐与锁定。测试会在应用音量归零后再检查播放、切歌和历史。x64 主机同时检查 x86。测试数据库由 Rust 单元测试生成当前选项，需要 Rust 工具链和含 node:sqlite 的 Node.js。 |
| `linux-build` | 在 Linux 上用本机架构生成 DEB 和便携包。 |
| `linux-qa` | 在 Linux 上比较两个包的可执行文件，再启动独立的 X11 会话，检查菜单文件、窗口操作，保存截图和进程采样。 |
| `linux-verify` / `linux-sign` | 用公开指纹校验发布文件，或用发布者的本地私钥签名并复验。 |
| `source` / `verify` | 单独归档到 `target/source/`，或检查 `dist/` 中完整的 Windows 和 macOS 包。 |
| `harmony` | 使用鸿蒙电脑工具链构建未签名 HAP。 |

命令行直接执行 `node scripts/dev.mjs <命令>`，追加 `--plan` 只显示执行步骤。终端交互、任务定义和平台验收分别维护在 [scripts/dev/](../scripts/dev/)。仅本机使用的配置写在忽略的 `local/dev.json`，同名设置优先于环境变量。可选项为 `APP_SIGNING_HOME`、`LINUX_ARCH`、`LINUX_DIST` 和 `WAVELEAF_TEST_MUSIC`。签名目录使用绝对路径。本机配置不写密码。

Linux 界面检查另需 Xvfb、xauth、Openbox、dbus-run-session、xdotool、xprop、ImageMagick、Vulkan 驱动与中文字体。用 `linux-build` 生成的包可直接验收，也可将 `LINUX_DIST` 指到本次的包目录。窗口测试在虚拟显示器内发送输入。WSLg、托盘和系统媒体会话需要单独验证。

## 完整字体与窗口验收

[霞鹜文楷](https://github.com/lxgw/LxgwWenKai/releases/tag/v1.530)与 [Mochi Mono](https://github.com/Euphrosina/mochi-mono) 两个 Regular 原文件合计 33.13 MiB。桌面程序内置约 11.26 MiB 的无损压缩数据。文楷按字形数据的类型重新排列字节，读入时还原原始顺序。Mochi Mono 直接压缩。两者都保留字形、布局表和元数据。每个进程按需注册字体，多窗口复用已加载的字库。切换后两套可能同时驻留至应用退出。

运行 `node scripts/package/fonts.mjs` 可离线验证两个原文件的 SHA-256。复现压缩资源时，将原始的 `LXGWWenKai-Regular.ttf`、`MochiMono-Regular.otf` 放进同一目录，执行 `node scripts/package/fonts.mjs --pack <目录>`。更换字体版本需要同步核对布局、长度和摘要。

`windows-release-qa` 在独立桌面运行 [窗口按钮检查](../scripts/check/captions.ps1)，分别发送客户区和非客户区点击。检查最大化、还原、最小化、关闭确认和 Esc 取消。Linux 在独立 X11 会话中检查同一组窗口动作。macOS 使用系统原生窗口按钮。

## Linux 签名与校验

校验入口使用仓库中的[发布公钥](../scripts/signing/linux.asc)和[固定指纹](../scripts/signing/linux.fingerprint)。保留文件名、相对路径、同名 `.asc` 签名及产品的 `SHA256SUMS.txt` 清单。 发布指纹为 `E15B 1CFE 5B1D 15F9 8772 8D66 6F1F F164 8B69 6B36`。

```sh
node scripts/package/sign-linux.mjs verify amd64 dist
```

需要 Node.js、GnuPG 和 gpgv。架构参数选择 `amd64` 或 `arm64`，最后一个参数可以指向单独的 Linux 交付目录。验证时依次检查文件、清单和签名。只校验无需私钥。发布者将 `verify` 换成 `sign`，在受信任环境读取本机密钥环。发布密钥默认位于本项目的 `local/signing/linux/`。CI 可用 `APP_SIGNING_HOME` 指定包含 `linux/` 的签名根目录。

## 开发环境

| 环境 | 准备项 |
| --- | --- |
| 共同依赖 | 支持 Rust 2024 的稳定工具链、Cargo、Node.js、PowerShell 7.4 或更高。格式和静态检查需要 rustfmt、Clippy |
| Windows | Rust MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK。完整的五目标发行流程在 Windows x64 主机运行 |
| macOS | Xcode 和与目标架构一致的 Rust 工具链。原生脚本使用 `rustc -vV` 报告的主机架构 |

构建使用 [Cargo.lock](../Cargo.lock)。首次准备依赖和跨平台工具可能需要网络。原生依赖检查和第三方许可汇总会调用离线 Cargo 命令，需要预先缓存对应目标的依赖。

## 开发启动

修改源码后退出已打开的开发实例，再运行 [dev.ps1](../scripts/dev.ps1)。第一条命令只预览操作和数据目录。

```powershell
pwsh -NoProfile -File scripts/dev.ps1 -Build -WhatIf
pwsh -NoProfile -File scripts/dev.ps1 -Action dev
```

菜单中选择 `dev` 会增量编译当前源码，成功后启动 Cargo 本次返回的程序。普通重启保留开发数据。在 PowerShell 中使用 `.\scripts\dev.ps1 -Build:$false` 可跳过编译，直接打开默认 `target/debug/` 下的程序。只编译可执行 `cargo build --locked --bin waveleaf --target-dir target`。

脚本默认把数据放在 `local/dev-data/`。需要隔离验收时，可在单独的 PowerShell 会话中设置 `WAVELEAF_DATA` 为未使用的绝对路径。下例假设已在 `target/demo-music/` 准备好有权使用的演示音频。`-Music` 会把该文件夹加入这份配置并保存。

```powershell
$env:WAVELEAF_DATA = Join-Path (Get-Location).Path 'target/demo-profile'
pwsh -NoProfile -File scripts/dev.ps1 -Music ./target/demo-music
```

数据隔离只覆盖应用数据。登录启动、快捷方式和系统安装仍会影响当前用户。普通开发和截图验收应保持登录启动关闭，使用隔离的测试素材。

## 静态检查和单元测试

```powershell
node sourcemap/map.mjs check
node scripts/check/locales.mjs
node scripts/check/plugins.mjs
node scripts/package/verify-native.mjs
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

- [源码地图检查](../sourcemap/map.mjs)核对入口、路径和 [INDEX.md](../sourcemap/INDEX.md)。改动入口或移动文件后，运行 `node sourcemap/map.mjs update` 并复查生成差异。
- [语言检查](../scripts/check/locales.mjs)核对 TSV 词条、占位符和源代码引用。
- [插件检查](../scripts/check/plugins.mjs)核对目录格式、标识和浅深两套歌词配色。
- [原生依赖检查](../scripts/package/verify-native.mjs)无参数时检查五个发布目标的锁定依赖树。逐包的二进制检查由打包和复验流程调用。
- 若锁文件、特性或依赖许可改变，先用 `node scripts/package/notices.mjs --list` 核对缺项。确认后用 `node scripts/package/notices.mjs` 重新生成 `assets/THIRD-PARTY.txt.br`，再构建。`--print` 可查看已打包的文本。

### 资源与局部刷新

- [界面字体](../src/ui/font.rs)与歌词共用按需注册的字体资源，应用、播放页歌词和桌面歌词独立保存所选字体。
- [曲库扫描](../src/storage/library.rs)在缓存全部命中时复用已有索引。重扫仍会检查外置歌词和封面。可用 `cargo test --locked --features qa warm_scan_keeps` 运行 5,000 首合成样本的回归测试。
- [播放区域](../src/ui/regions.rs)分开刷新进度、歌词和曲库。用 `cargo test --locked --features qa position_refreshes_only` 检查进度更新与歌词换行是否触发多余的列表渲染。

## 界面与音频验收

准备至少两首能正常播放和跳转的演示曲目，并提供可用的音频输出与桌面会话。以下命令会构建测试程序、运行测试、打开原生界面并写入截图。

```powershell
pwsh -NoProfile -File scripts/check/smoke.ps1 -Music ./target/demo-music
```

[smoke.ps1](../scripts/check/smoke.ps1) 默认覆盖简体中文、英语和日语。可加 `-Locale zh-CN` 缩小范围，或加 `-FullLibrary` 逐首检查解码与跳转，包括 50% 和 95% 位置。完整检查的样本需同时包含 FLAC 和 MP3。脚本使用隔离配置和应用内静音。每次运行新建 `target/qa/smoke-<编号>/` 及语言子目录，逐张核对输出。实测曲目详情会显示文件路径和输出设备，只发布人工核对过的演示图。

统计页截图使用为临时曲库生成的多日听歌记录，便于核对筛选结果与小时分布。截图流程还检查快速反向切换主题、曲目多选、艺术家和专辑排序、队列、播放设备浮层、统计、歌词排版和日志。Windows 以隐藏窗口检查歌词初次显示、悬停、锁定和解锁时的边角透明度、置顶及穿透，区分文字拖动区与播放按钮的命中结果，并验证拖出屏幕边缘后保留的控制区域。长列表包含多个首字母分段时，还会核对索引和定位按钮的位置。流程最后从托盘退出并检查主窗口保持隐藏。局部快捷键可在虚拟窗口内测试。全局注册、跨应用触发和全屏切换需在对应系统的独立桌面会话中检查，截图流程不会占用系统快捷键。

Windows 可在独立会话中验证系统媒体卡片和标题栏。将 `WAVELEAF_TEST_MUSIC` 设为隔离测试目录的绝对路径，放入两首超过 10 MB 且可播放 30 秒以上的 WAV 样本，再运行 `cargo run --locked --features qa --bin waveleaf -- --snapshots --check-session`。检查会用零音量发布临时播放会话，按随机曲名匹配本次运行的实例，从系统读回曲名、艺术家、专辑和封面，测试暂停、定位、恢复和切歌。常规页和展开页还会在进度刷新后检查三个标题栏按钮的命中区域。

批量文件测试只在临时目录使用合成样本。先执行 `cargo test --locked --all-features storage::operations`，再检查同名目标保护、取消后保留已完成项、重扫后的队列与收藏引用。播放验证可用 `cargo test --locked --all-features five_playable_partial_files` 区分可解码片段与损坏文件。

已构建对应平台的 Windows 便携 ZIP 后，可在兼容的 Windows 主机运行以下命令。

```powershell
pwsh -NoProfile -File scripts/check/portable.ps1 -Arch x64 -Music ./target/demo-music
```

[portable.ps1](../scripts/check/portable.ps1) 对照同批次 `target/` 程序，从 ZIP 解压后以零应用音量验证导入、索引、播放、切歌和历史。默认使用临时目录。`-PreparePreview` 会改为保留 `local/preview/` 中的预览副本，使用默认音量并索引给定曲库。已有预览时脚本会停止。

## 打包

**打包前请退出开发版。** `scripts/package/` 下的 `all.ps1`、`windows.ps1` 和 `macos.ps1` 会先清空本仓的 `dist/` 和 `local/dev-data/`，开发目录中的歌单、索引和设置也会删除。多架构用 `all.ps1` 一次构建，整批只清理一次。运行 `./scripts/lib/reset-package.ps1 -WhatIf` 可查看范围。仅归档源码或验包不清理。

### Windows x64 主机

[all.ps1](../scripts/package/all.ps1) 依次构建 Windows x64、arm64、x86 与 macOS arm64、x86_64。完整流程会再创建源码包、写入清单并校验。成品位于 `dist/`。

```powershell
pwsh -NoProfile -File scripts/package/all.ps1
```

只构建一个平台可加 `-WindowsOnly` 或 `-MacOnly`，二者互斥。进一步选架构可加 `-WindowsArch x64` 或 `-MacArch arm64`。以下是独立构建和按目标复验的示例。

```powershell
pwsh -NoProfile -File scripts/package/windows.ps1 -Arch x64
pwsh -NoProfile -File scripts/package/verify-release.ps1 -Platforms Windows -WindowsArch x64
pwsh -NoProfile -File scripts/package/macos.ps1 -Arch arm64
pwsh -NoProfile -File scripts/package/verify-release.ps1 -Platforms arm64
```

| 入口 | `-Arch` 选项 | 每个架构的产物 |
| --- | --- | --- |
| [windows.ps1](../scripts/package/windows.ps1) | `x64`、`arm64`、`x86` | 安装 EXE 和便携 ZIP |
| [macos.ps1](../scripts/package/macos.ps1) 在 Windows 运行 | `arm64`、`x86_64` | 安装 ZIP 和便携 ZIP |

部分构建只留下所选目标的文件。需要完整清单时运行全量构建。

### Mac 主机

```powershell
pwsh -NoProfile -File scripts/package/macos.ps1
```

本机构建按 Rust 主机架构输出安装 DMG 与便携 ZIP。部署目标为 macOS 12.0。默认使用临时签名，可通过 `WAVELEAF_SIGN_IDENTITY` 指定签名身份。正式分发前还需处理公证并完成实机验证。Windows 全量复验读取交叉构建的安装 ZIP，Mac 本机的 DMG 需单独验收。

## 源码包与复验

**仅检查源码包**时，下面的命令在 `target/source/` 写入并复验 `Waveleaf-Source.zip` 与单项 `SHA256SUMS.txt`，不需要可执行包。

```powershell
pwsh -NoProfile -File scripts/package/bundle-source.ps1 -SourceOnly
pwsh -NoProfile -File scripts/package/verify-release.ps1 -SourceOnly
```

[bundle-source.ps1](../scripts/package/bundle-source.ps1) 按 [release.ps1](../scripts/lib/release.ps1) 允许的路径收集项目文件，顶层目录为 `waveleaf-desktop/`。源码包包含 README、协作规则、GPL-3.0-only 许可、源码地图、文档与插图、源码、构建脚本、语言表、锁文件和内嵌资源。选择依据是当前工作树与路径规则，未跟踪文件也可能入包。

**复验完整发行包**时，保留对应构建的 `target/`。如果五个目标都已就绪，只需更新源码包和清单，可先运行 `pwsh -NoProfile -File scripts/package/bundle-source.ps1`。常规复验运行以下命令即可。

```powershell
pwsh -NoProfile -File scripts/package/verify-release.ps1
```

[verify-release.ps1](../scripts/package/verify-release.ps1) 检查安装载荷、便携包、架构、资源和源码内容，并核对 `dist/SHA256SUMS.txt` 中的 11 项摘要，即五对安装版与便携版加一个源码包。只有明确要重写清单时才加 `-WriteHashes`。正常复验应保留原清单，以便发现差异。

## 平台验收

Windows 打包后，运行 `cargo test --locked --features packed-setup --bin waveleaf measure_release_install -- --ignored --nocapture`，在临时目录内核对程序、卸载器和安装记录的长度。移除后会检查测试歌曲是否保留。测 x86 时给 Cargo 加 `--target i686-pc-windows-msvc`，测试进程与待测程序要同架构。

安装完成后，核对每条路径可复制，右侧「打开」能进入对应目录。程序目录须有 `Uninstall.exe` 或 `Uninstall.app`。双击只打开选择页，取消后文件保持不变。用隔离目录检查仅清理索引、移除程序与系统项、全部清理三种情况，始终保留原始音乐。再次关闭主窗口应沿用上次的选择，托盘菜单可恢复窗口和退出。

| 范围 | 需要确认 |
| --- | --- |
| Windows 10 / 11 | 在对应架构支持的系统上验证普通用户启动、安装与卸载、便携路径、不同缩放比例、音频设备和应用音量 |
| macOS 交叉构建 | 检查 Mach-O 架构、原生库导入、签名结构、Metal 资源、安装载荷与便携应用的一致性 |
| Mac 实机 | Apple 芯片与 Intel 分别验证应用启动、系统权限、窗口与 Metal 渲染、曲库拖入、Core Audio 播放与设备切换、控制中心的曲目信息和按键、Finder 替身图标、同步歌词、安装和卸载。按授权另测登录项与数据位置变更 |

交叉构建与静态检查无法确认真实设备上的音频、图形、系统授权和登录行为。验收记录应分别写明主机、目标架构、实际运行的步骤与待验证项。

## Linux

听澜使用 Rust 和 GPUI，支持 X11 和 Wayland 后端。程序和打包脚本使用同一套桌面代码。打包在目标架构的 glibc 系统上执行，生成 `.deb` 和便携 `.tar.xz`。支持的构建目标为 x86_64、aarch64。使用相同架构且能满足包依赖的发行版验证。Windows 和 macOS 的 PowerShell 打包入口单独维护。

开发环境需要当前稳定版 Rust、Node.js、系统编译工具、桌面协议和图形开发库。Debian 环境可按下列清单准备。运行时请安装可用的 Vulkan 驱动、中文字体及桌面文件选择器。插件目录在线刷新使用系统的 `/usr/bin/curl`，离线浏览和本地导入无需联网。

```sh
sudo apt-get install build-essential pkg-config cmake ninja-build libclang-dev \
  libfontconfig1-dev libfreetype-dev libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev \
  libx11-dev libwayland-dev libxrandr-dev libxi-dev libxcursor-dev libxext-dev \
  libxinerama-dev libxrender-dev libxfixes-dev libudev-dev libvulkan-dev libgtk-3-dev \
  libdbus-1-dev libssl-dev libsqlite3-dev libegl-dev libxdo-dev libgl1-mesa-dev \
  libasound2-dev libpulse-dev dpkg-dev xz-utils desktop-file-utils xdg-utils \
  nodejs curl fonts-noto-cjk
cargo test --locked --workspace --all-features
node scripts/package/linux.mjs
```

[打包脚本](../scripts/package/linux.mjs)会解析动态库依赖并验证输出。安装版由系统包管理器维护，默认数据目录为 `$XDG_DATA_HOME/waveleaf`。便携版要连同 `data/portable.flag` 解压至可写目录。

验收时分别检查主窗口最小化、最大化、还原、边缘缩放和托盘。托盘依赖桌面环境提供 StatusNotifierItem 支持。还需检查 MPRIS、音频输出、桌面歌词置顶与鼠标穿透。全局热键和窗口定位需分别在 X11 与实际 Wayland 合成器验证。不要从 X11 的结果推断 Wayland 权限。

## 鸿蒙电脑

首次构建还需 `curl` 与 `tar`。[准备脚本](../harmony/prepare-brotli.mjs)下载固定版本的 [Brotli 1.2.0](https://github.com/google/brotli/releases/tag/v1.2.0)，核对 SHA-256 后只编译解码器。离线构建可将 `BROTLI_ARCHIVE` 指向同一份 `v1.2.0` 源码压缩包的绝对路径。HAP 里只存压缩字库。选择字体时，工作线程从资源流还原整份文件，再注册到当前进程并检查实际字形来源。

[ArkUI 页面](../harmony/entry/src/main/ets/pages/Index.ets)调用独立的 [Rust 核心](../harmony/core/src/lib.rs)。入口包含系统文件选择、音频播放、队列、封面和歌词。系统能力不足时显示文件名，后台播放还取决于设备授权。与桌面共享[插件清单](../plugins/catalog.tsv)及[校验代码](../src/domain/plugins/registry.rs)。GPUI 窗口与桌面系统集成不进入该 HAP。

准备 HarmonyOS SDK 5.1.0（API 18）、DevEco 构建工具、JDK 17、Node.js 和 Rust。配置 `DEVECO_SDK_HOME`，将 `ohpm`、`hvigorw` 加入 PATH。从仓库根目录执行以下命令。

```sh
rustup target add aarch64-unknown-linux-ohos
cargo test --locked --manifest-path harmony/core/Cargo.toml
export OHOS_NDK_HOME="$DEVECO_SDK_HOME/default/openharmony/native"
bash harmony/build.sh
```

[脚本](../harmony/build.sh)将 arm64 静态库和插件目录交给 Hvigor。产物位于 `harmony/entry/build/default/outputs/default/`。配置个人签名前为未签名 HAP。请在 DevEco 中选择自己的调试或发布签名，证书和本机配置留在仓库外。

## 签名备份与恢复

当前项目的签名材料放在 `local/signing/`，不随 Git、源码包和应用分发。备份工具使用 Windows 当前账户保护本地口令，依赖 PowerShell 7.4+ 和 Git for Windows 自带的 GnuPG。请在可信工作副本和私密终端操作。不要对项目执行会删除忽略文件的清理命令。

| 操作 | 在项目根目录运行 |
| --- | --- |
| 查看本地目录并初始化访问权限 | `pwsh -NoProfile -File scripts/signing/backup.ps1 -Init` |
| 首次备份已有签名材料 | `pwsh -NoProfile -File scripts/signing/backup.ps1 -Create` |
| 检查备份与当前签名身份 | `pwsh -NoProfile -File scripts/signing/backup.ps1 -Check` |
| 本人查看恢复码 | `pwsh -NoProfile -File scripts/signing/backup.ps1 -ShowRecoveryCode` |
| 从离线备份恢复 | `pwsh -NoProfile -File scripts/signing/backup.ps1 -Restore` |

1. 先执行检查，将 `local/signing/backup/waveleaf-desktop-recovery.zip.gpg` 复制到其他存储介质。每个项目有独立恢复码。关闭录屏和终端转录后，使用查看命令并手动输入 `SHOW`，将恢复码存入独立的密码管理器。不要把码贴到命令参数、聊天、日志或工单中。
2. 在新机器的可信项目中先运行 `-Init`，把加密包按原文件名放回 `local/signing/backup/`。运行 `-Restore`，按提示输入恢复码，再执行 `-Check` 和发布包验签。已有签名目录不会被覆盖。
3. 私钥、口令与恢复码遗失可能导致无法发布更新。仅复制受当前 Windows 用户保护的 `.dpapi` 文件无法在另一账户恢复。请定期验证离线副本。
