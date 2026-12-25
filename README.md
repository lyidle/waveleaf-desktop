<p align="center">
  <img src="docs/icon.png" alt="听澜应用图标" width="88" height="88">
</p>
<h1 align="center">听澜 · Waveleaf</h1>
<p align="center">
  <strong>打开熟悉的文件夹，听见久违的歌。</strong><br>
  Windows · macOS · Linux · HarmonyOS · 本地音乐播放器
</p>

<p align="center">
  <a href="docs/guide.md#添加音乐"><img src="docs/start.svg" alt="添加音乐" height="36"></a>
  <a href="docs/guide.md"><img src="docs/guide.svg" alt="使用指南" height="36"></a>
  <a href="docs/build.md"><img src="docs/build.svg" alt="从源码构建" height="36"></a>
</p>

<p align="center">
  <a href="docs/expanded.png"><img src="docs/expanded.png" alt="展开播放详情，《晚风入海》的封面和同步歌词并排显示，底部保留播放控制" width="100%"></a>
  <br>
  <sub>点开封面读歌词，点一句跳到那一刻。图中曲目均为演示数据，点击图片可查看原图。</sub>
</p>

<p align="center"><a href="#平台与版本">平台与版本</a> · <a href="docs/plugins.md">插件中心</a> · <a href="https://github.com/lyidle/waveleaf-mobile">手机版</a> · <a href="sourcemap/INDEX.md">源码地图</a></p>

## 听自己的收藏

把音乐文件夹拖进窗口，听澜会逐层找出歌曲。选中一首开始播放，再去翻另一张专辑、搜一位艺术家，下一首仍沿用刚才的队列。艺术家和专辑按封面排列，可以搜索、排序、整组插播或创建歌单。在「统计」里展开格式与音质分布，了解近 7 天、近 30 天、今年或全部的听歌习惯。

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/first-run.png"><img src="docs/first-run.png" alt="第一次打开听澜时的添加文件夹入口" width="100%"></a><br>
      <strong>从文件夹开始</strong><br>
      可分次添加几个目录。子文件夹一起扫描，重复路径只显示一次。<br>
      <a href="docs/guide.md#添加音乐">管理曲库与音频格式 →</a>
    </td>
    <td width="50%" valign="top">
      <a href="docs/player.png"><img src="docs/player.png" alt="浅色音乐库中的歌曲列表、侧栏和底部播放栏" width="100%"></a><br>
      <strong>在几千首歌里找一首</strong><br>
      输入艺术家和歌名，或将鼠标移到长列表右侧，沿首字母索引拖动。中文歌名可按拼音首字母定位。<br>
      <a href="docs/guide.md#快捷导航">查看排序、索引与快捷键 →</a>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/player-dark.png"><img src="docs/player-dark.png" alt="深色音乐库和底部切歌、音量与播放设备控件" width="100%"></a><br>
      <strong>从音箱换到耳机</strong><br>
      点击耳机图标选择输出设备，点击音量图标静音或恢复。悬停或滚动可调音量。<br>
      <a href="docs/guide.md#播放与歌词">控制播放与同步歌词 →</a>
    </td>
    <td width="50%" valign="top">
      <a href="docs/palette.png"><img src="docs/palette.png" alt="外观设置中的主色选择器、配色风格和实时预览" width="100%"></a><br>
      <strong>把喜欢的颜色留下来</strong><br>
      从经典、莫奈和 Catppuccin 的 17 套预设出发，调整主色与对比度，预览后再保存。<br>
      <a href="docs/guide.md#设置与主题">自定义与分享配色 →</a>
    </td>
  </tr>
</table>

### 调整接下来的歌曲

在音乐库或播放页点底栏的队列按钮，右侧面板会滑入。点定位图标找回当前歌曲，点减号将一首歌移出本次队列。底部仍然可以切歌、暂停和调节音量。

[![右侧播放队列和保持可用的播放控制栏](docs/queue-drawer.png)](docs/queue-drawer.png)

## 平台与版本

**0.1.0**　·　Windows x64 安装包 **17.63 MiB**　·　便携包 **18.85 MiB**

| 系统 | 架构与格式 | 本次验证 |
| --- | --- | --- |
| Windows 10 22H2、Windows 11 | x64、ARM64，Windows 10 另有 x86。EXE 安装包和便携 ZIP | Windows 11 x64 已验证原生界面。三种架构均已构建并检查包内容。 |
| macOS 12 及以上 | Apple 芯片 arm64、Intel x86_64。安装向导和便携 ZIP | 已交叉构建，检查 Mach-O、载荷与临时签名。未做 Apple 公证和 Mac 实机验证。 |
| Linux | amd64，DEB 和便携 tar.xz。此批二进制需要 glibc 2.39 及相应运行库 | Debian 13 已检查安装、覆盖安装和卸载。在隔离的 X11 和 Wayland（labwc）窗口测试最小化、最大化、还原和关闭。WSL2 另测 XWayland 和托盘菜单。 |
| 鸿蒙电脑 | HarmonyOS 5.1.0，API 18，arm64-v8a。ArkUI 与 Rust 核心 | 已构建未签名 HAP。真机运行需要本地签名，功能范围见[鸿蒙电脑](docs/build.md#鸿蒙电脑)。 |

Linux 还提供 arm64 本机构建入口，本轮未验证该架构。Windows 包未附 Authenticode 签名。[Linux 签名与校验](docs/build.md#linux-签名与校验) · [开发菜单](docs/build.md#开发菜单与隔离验收) · [插件开发](docs/plugins.md) · [手机版](https://github.com/lyidle/waveleaf-mobile)

## 开始使用

在「设置 → 常规设置 → 界面字体」选择**霞鹜文楷**或 **Mochi Mono**。播放页和桌面歌词各有自己的字体选项，三处默认使用文楷。鸿蒙电脑版在设置中分别选择应用字体和歌词字体。

Windows、macOS 和 Linux 使用 Rust 与 GPUI，鸿蒙电脑使用 ArkUI 与 Rust。手机应用独立维护在 [waveleaf-mobile](https://github.com/lyidle/waveleaf-mobile)。

听澜尚未发布。[构建说明](docs/build.md)列出了开发版、安装版和便携版的生成方式。已有构建包时，请先核对来源与校验值，再按[安装与便携](docs/guide.md#安装与便携)选择适合设备的版本。

- **添加**　点侧栏「文件夹」旁的加号或拖入音乐文件夹。支持 MP3、FLAC、WAV、Ogg Vorbis 和常见 M4A 音频。
- **播放**　应用音量默认 100%。默认单击专辑或艺术家封面查看曲目。歌曲默认双击播放，歌单和文件夹默认双击打开。可在「设置 → 常规设置 → 列表打开方式」分别设置歌曲与播放队列、歌单与文件夹、艺术家与专辑的单击或双击行为。也可直接选择「播放全部」「随机播放」。右键可插到下一首、加入歌单、查看歌曲信息，也能就地查看艺术家和专辑。点右上角的批量操作可以只播放选中的歌曲。
- **跟唱**　把同名的 UTF-8 歌词文件放在歌曲旁边，例如 `晚风入海.flac` 和 `晚风入海.lrc`。点底栏封面展开，或打开独立的桌面歌词窗口。歌词默认居中，滚轮可查看上下文。「设置 → 播放器歌词」与封面展开后的「歌词样式」共用设置。桌面歌词默认用「朱砂」，明暗模式跟随应用，可在「设置 → 桌面歌词」单独调整排版、配色和悬停背景。点左下角时间可直接跳转。按住歌词或空白处可将窗口部分拖出屏幕。控制条会留在屏幕内。底栏和托盘都能单独锁定或解锁歌词。锁定后鼠标穿透歌词，移到控制条原来的位置也能解锁。

<details>
<summary><strong>键盘操作与长列表定位</strong></summary>

在音乐库按 <kbd>Ctrl</kbd> + <kbd>F</kbd> 或 <kbd>⌘</kbd> + <kbd>F</kbd> 搜索，按 <kbd>Enter</kbd> 播放首个可播放结果。焦点离开搜索框后，<kbd>空格</kbd> 播放或暂停，<kbd>←</kbd> 和 <kbd>→</kbd> 切歌。<kbd>Esc</kbd> 可收起详情、返回音乐库或清空搜索。在「设置 → 快捷键」选择「清空全部」可同时解除应用内和全局快捷键，选择「恢复默认」可以找回。

长列表支持 `0 · A–Z · #` 索引。按艺术家、专辑排序时索引随列切换。向下滚动后，右下角可以回到顶部或定位当前歌曲。[了解索引的显示条件](docs/guide.md#快捷导航)

</details>

<details>
<summary><strong>关闭窗口、后台播放与数据位置</strong></summary>

播放后，可以直接从 Windows 媒体卡片或 Mac「正在播放」暂停、继续和切歌。首次关闭可选择退出，或隐藏窗口继续播放。在「设置 → 常规设置」可以随时更改。Windows 右键点击托盘图标，Mac 点击或右键点击菜单栏图标，就能切歌、暂停、开关桌面歌词、静音或退出。从托盘或菜单栏退出时主窗口保持隐藏，遇到保存问题会单独提示。

在「设置 → 插件中心」发现歌词配色，订阅后到「已安装」启用并应用。可以预览明暗两组颜色，手动检查更新或导入本地作品。详见[插件制作与投稿](docs/plugins.md)。

在「设置 → 存储与迁移」可以备份全部配置、分项导入，或导出和清理运行日志。「本机存储」可复制路径、打开目录，也可输入路径或选择文件夹。运行同架构的新版安装包可[原位升级](docs/guide.md#安装与便携)，曲库和偏好保留。安装目录里的 `Uninstall.exe` 或 `Uninstall.app` 可以分项清理，音乐文件始终保留。

安装版与便携版分别将数据库、缓存和日志保存在各自程序旁的 `data/` 中，Mac 上与 `Waveleaf.app` 并排。你的音乐文件仍在原文件夹。登录时启动默认关闭，只有在向导或常规设置中选择后，听澜才会为当前用户登记登录项。切换数据目录会复制设置和索引，并保留原目录和音乐文件。

[启动选项与权限](docs/guide.md#普通启动与登录授权) · [备份与更改数据目录](docs/guide.md#数据位置与备份) · [Mac 实机验收范围](docs/build.md#平台验收)

</details>

<details>
<summary><strong>开发、验证与打包</strong></summary>

听澜使用 Rust 2024 和 GPUI Kit 构建原生窗口，使用 Rodio、CPAL、Symphonia 与 Lofty 处理音频及标签。准备好[开发环境](docs/build.md#开发环境)后，在仓库根目录运行以下命令。

在项目根目录打开[开发菜单](docs/build.md#开发菜单与隔离验收)。Windows 选 **1 · 启动 Windows 开发版** 后按回车，或用 `-Build` 直接启动。菜单支持方向键和行首快捷键，按 P 预览。

```powershell
.\scripts\dev.ps1                  # 打开菜单
.\scripts\dev.ps1 -Build           # 跳过菜单，增量编译并启动开发版
.\scripts\dev.ps1 windows-qa -Plan # 查看独立界面验收步骤
node scripts/dev.mjs --list
```

日常开发、隔离沙盒和每轮验收分别使用 `local/dev-data/`、`local/sandbox/` 和 `target/qa/`。**运行 Windows 或 Mac 全量打包脚本前请备份。本批打包会清空本仓的 `dist/` 和 `local/dev-data/`，开发目录中的歌单、索引和设置一并清除。**

[构建与检查](docs/build.md) · [打包脚本](docs/packaging.md) · [源码地图](sourcemap/INDEX.md) · [协作规则](AGENTS.md)

</details>

## 许可与致谢

听澜以 [GPL-3.0-only](LICENSE) 提供。字体分别遵循 [霞鹜文楷](assets/OFL-LXGW.txt)与 [Mochi Mono](assets/OFL-Mochi.txt) 随附的 SIL Open Font License 1.1。图标来自 [Lucide](assets/LICENSE-LUCIDE)。在「设置 → 关于听澜」可查看应用许可，选择「导出全部」保存完整许可与第三方声明。
