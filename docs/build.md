# 听澜构建与验证

[项目首页](../README.md) · [使用指南](guide.md) · [打包速查](packaging.md) · [源码地图](../sourcemap/INDEX.md)

以下命令在含有 [Cargo.toml](../Cargo.toml) 的项目根目录运行。按需要选择相应章节。开发启动、界面验收、打包分别有独立入口。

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
pwsh -NoProfile -File scripts/dev.ps1 -WhatIf
pwsh -NoProfile -File scripts/dev.ps1
```

脚本默认增量编译当前源码，成功后启动 Cargo 本次返回的程序。普通重启保留开发数据。在 PowerShell 中使用 `.\scripts\dev.ps1 -Build:$false` 可跳过编译，直接打开默认 `target/debug/` 下的程序。只编译可执行 `cargo build --locked --bin waveleaf --target-dir target`。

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
node scripts/package/font.mjs
node scripts/package/verify-native.mjs
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

- [源码地图检查](../sourcemap/map.mjs)核对入口、路径和 [INDEX.md](../sourcemap/INDEX.md)。改动入口或移动文件后，运行 `node sourcemap/map.mjs update` 并复查生成差异。
- [语言检查](../scripts/check/locales.mjs)核对 TSV 词条、占位符、源代码引用和内嵌字体字形。
- [字体验证](../scripts/package/font.mjs)离线还原霞鹜文楷 Regular 1.530 并核对完整 SHA-256。仅当传入原版 TTF 路径时才重建压缩文件。
- [原生依赖检查](../scripts/package/verify-native.mjs)无参数时检查五个发布目标的锁定依赖树。逐包的二进制检查由打包和复验流程调用。
- 若锁文件、特性或依赖许可改变，先用 `node scripts/package/notices.mjs --list` 核对缺项。确认后用 `node scripts/package/notices.mjs` 重新生成 `assets/THIRD-PARTY.txt.br`，再构建。`--print` 可查看已打包的文本。

### 资源与局部刷新

- [字体打包](../scripts/lib/font-pack.mjs)将字形数据分组后压缩成 [LXGWWenKai-Regular.packed.br](../assets/LXGWWenKai-Regular.packed.br)。[启动时还原](../src/ui/font/glyphs.rs)直接写入最终字体缓冲区，保留整套字形。更换版本时需同时核对表偏移、尺寸、摘要与字体许可。
- [曲库扫描](../src/storage/library.rs)在缓存全部命中时复用已有索引。重扫仍会检查外置歌词和封面。可用 `cargo test --locked --features qa warm_scan_keeps` 运行 5,000 首合成样本的回归测试。
- [播放区域](../src/ui/regions.rs)分开刷新进度、歌词和曲库。用 `cargo test --locked --features qa position_refreshes_only` 检查进度更新与歌词换行是否触发多余的列表渲染。

## 界面与音频验收

准备至少两首能正常播放和跳转的演示曲目，并提供可用的音频输出与桌面会话。以下命令会构建测试程序、运行测试、打开原生界面并写入截图。

```powershell
pwsh -NoProfile -File scripts/check/smoke.ps1 -Music ./target/demo-music
```

[smoke.ps1](../scripts/check/smoke.ps1) 默认覆盖简体中文、英语和日语。可加 `-Locale zh-CN` 缩小范围，或加 `-FullLibrary` 逐首检查解码与跳转，包括 50% 和 95% 位置。完整检查的样本需同时包含 FLAC 和 MP3。脚本使用隔离配置和应用内静音。每次运行新建 `target/qa/smoke-<编号>/` 及语言子目录，逐张核对输出。实测曲目详情会显示文件路径和输出设备，只发布人工核对过的演示图。

统计页截图使用为临时曲库生成的多日听歌记录，便于核对筛选结果与小时分布。截图流程还检查快速反向切换主题、曲目多选、艺术家和专辑排序、队列、播放设备浮层、统计、歌词排版和日志。Windows 以隐藏窗口验证歌词置顶与锁定穿透。局部快捷键可在虚拟窗口内测试。全局注册、跨应用触发和全屏切换需在对应系统的独立桌面会话中检查，截图流程不会占用系统快捷键。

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

[bundle-source.ps1](../scripts/package/bundle-source.ps1) 按 [release.ps1](../scripts/lib/release.ps1) 允许的路径收集项目文件，顶层目录为 `waveleaf/`。源码包包含 README、协作规则、GPL-3.0-only 许可、源码地图、文档与插图、源码、构建脚本、语言表、锁文件和内嵌资源。选择依据是当前工作树与路径规则，未跟踪文件也可能入包。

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
