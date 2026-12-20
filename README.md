<p align="center">
  <img src="docs/icon.png" alt="听澜应用图标" width="88" height="88">
</p>
<h1 align="center">听澜 · Waveleaf</h1>
<p align="center">
  <strong>打开熟悉的文件夹，听见久违的歌。</strong><br>
  为 Windows 和 macOS 设计的本地音乐播放器
</p>

<p align="center">
  <a href="docs/guide.md#添加音乐"><img src="docs/start.svg" alt="添加音乐" height="36"></a>
  <a href="docs/guide.md"><img src="docs/guide.svg" alt="使用指南" height="36"></a>
  <a href="docs/build.md"><img src="docs/build.svg" alt="从源码构建" height="36"></a>
</p>

<p align="center">
  <a href="docs/expanded.png"><img src="docs/expanded.png" alt="展开播放详情，晚风入海的封面和同步歌词并排显示，底部保留播放控制" width="100%"></a>
  <br>
  <sub>点开封面读歌词，点一句跳到那一刻。图中曲目均为演示数据，点击图片可查看原图。</sub>
</p>

## 听自己的收藏

把音乐文件夹拖进窗口，听澜会逐层找出歌曲。选中一首开始播放，再去翻另一张专辑、搜一位歌手，下一首仍沿用刚才的队列。音乐保留在原来的位置，收藏、播放记录和配色单独保存。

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
      输入歌手和歌名，或拖动长列表右侧的首字母索引。中文歌名可按拼音首字母定位。<br>
      <a href="docs/guide.md#快捷导航">查看排序、索引与快捷键 →</a>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/player-dark.png"><img src="docs/player-dark.png" alt="深色音乐库和底部切歌、音量与播放设备控件" width="100%"></a><br>
      <strong>从音箱换到耳机</strong><br>
      在底栏进入播放设备设置。跟随系统默认输出，或指定常用设备。<br>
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

## 开始使用

听澜尚未发布。[构建说明](docs/build.md)列出了开发版、安装版和便携版的生成方式。已有构建包时，请先核对来源与校验值，再按[安装与便携](docs/guide.md#安装与便携)选择适合设备的版本。

- **添加**　点「添加文件夹」或拖入音乐文件夹。支持 MP3、FLAC、WAV、Ogg Vorbis 和常见 M4A 音频。
- **播放**　单击歌曲或点「播放全部」。底栏可切歌、拖动进度、调音量，也能切换随机播放和单曲循环。
- **跟唱**　把同名的 UTF-8 歌词文件放在歌曲旁边，例如 `晚风入海.flac` 和 `晚风入海.lrc`。点底栏封面展开，再点一次收起。

<details>
<summary><strong>键盘操作与长列表定位</strong></summary>

在音乐库按 <kbd>Ctrl</kbd> + <kbd>F</kbd> 或 <kbd>⌘</kbd> + <kbd>F</kbd> 搜索，按 <kbd>Enter</kbd> 播放首个可播放结果。焦点离开搜索框后，<kbd>空格</kbd> 播放或暂停，<kbd>←</kbd> 和 <kbd>→</kbd> 切歌。<kbd>Esc</kbd> 可收起详情、返回音乐库或清空搜索。

长列表支持 `0 · A–Z · #` 索引。按歌手、专辑排序时索引随列切换。右下角可以回到顶部或定位当前歌曲。[了解索引的显示条件](docs/guide.md#快捷导航)

</details>

<details>
<summary><strong>关闭窗口、后台播放与数据位置</strong></summary>

首次关闭可选择退出，或隐藏窗口继续播放。在「设置 → 常规设置」可以随时更改。右键点击 Windows 托盘图标或点击 Mac 菜单栏图标，就能切歌、暂停、静音或退出。

安装向导和常规设置都支持手填路径和选择文件夹。运行同架构的新版安装包可[原位升级](docs/guide.md#安装与便携)，曲库和偏好保留。安装目录里的 `Uninstall.exe` 或 `Uninstall.app` 可以分项清理，音乐文件始终保留。

日常打开播放器即可。登录时启动默认关闭，只有在向导或常规设置中选择后，听澜才会为当前用户登记登录项。切换数据目录会复制设置和索引，并保留原目录和音乐文件。

[启动选项与权限](docs/guide.md#普通启动与登录授权) · [备份与更改数据目录](docs/guide.md#数据位置与备份) · [Mac 实机验收范围](docs/build.md#平台验收)

</details>

<details>
<summary><strong>开发、验证与打包</strong></summary>

听澜使用 Rust 2024 和 GPUI Kit 构建原生窗口，使用 Rodio、CPAL、Symphonia 与 Lofty 处理音频及标签。准备好[开发环境](docs/build.md#开发环境)后，在仓库根目录运行以下命令。

```powershell
pwsh -NoProfile -File scripts/dev.ps1 -Build
```

[构建与检查](docs/build.md) · [打包脚本](docs/packaging.md) · [源码地图](sourcemap/INDEX.md) · [协作规则](AGENTS.md)

</details>

## 许可与致谢

听澜以 [GPL-3.0-only](LICENSE) 提供。原生窗口、字体、多语言和安装结构沿用 LeafNote 的设计，配色编辑器与预设源自 StackPilot。感谢 [霞鹜文楷](assets/OFL.txt) 和 [Lucide](assets/LICENSE-LUCIDE)。在「设置 → 关于听澜」可查看应用许可，选择「导出全部」保存完整许可与第三方声明。
