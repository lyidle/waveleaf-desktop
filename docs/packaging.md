# 听澜开发与打包脚本

在仓库根目录执行以下命令。发行脚本需要 PowerShell 7.4 或更高版本、Rust 2024 稳定工具链、Node.js。Windows 构建主机需要 x64 MSVC 和 Windows SDK，Mac 需要 Xcode。

## 开发

```powershell
pwsh -NoProfile -File scripts/dev.ps1
pwsh -NoProfile -File scripts/dev.ps1 -WhatIf
node scripts/check/locales.mjs
node scripts/package/verify-native.mjs
```

脚本默认增量编译当前源码，成功后启动 Cargo 本次返回的程序。普通重启保留开发数据。使用 `.\scripts\dev.ps1 -Build:$false` 可跳过编译，直接打开默认 `target/debug/` 下的程序。`-WhatIf` 仅预览操作。开发数据默认为 `local/dev-data/`，可用 `WAVELEAF_DATA` 指向独立目录。指定 `-Music` 可向开发配置添加音乐文件夹。

**打包前请退出开发版。** `scripts/package/` 下的 `all.ps1`、`windows.ps1` 和 `macos.ps1` 会先清空本仓的 `dist/` 和 `local/dev-data/`，开发目录中的歌单、索引和设置也会删除。多架构用 `all.ps1` 一次构建，整批只清理一次。运行 `./scripts/lib/reset-package.ps1 -WhatIf` 可查看范围。仅归档源码或验包不清理。

## Windows x64 主机

```powershell
pwsh -NoProfile -File scripts/package/all.ps1
pwsh -NoProfile -File scripts/package/verify-release.ps1
```

全量入口依次构建 Windows x64、arm64、x86 和 macOS arm64、x86_64。每个目标生成安装包、便携 ZIP，随后创建 `dist/Waveleaf-Source.zip` 和 `dist/SHA256SUMS.txt`，校验 11 个文件。复验时保留本次构建的 `target/` 目录，用于比对组装后的程序、安装器和 Metal 资源。

只构建一个平台时，在 `all.ps1` 后加 `-WindowsOnly` 或 `-MacOnly`，架构分别由 `-WindowsArch`、`-MacArch` 指定。以下两条命令各自开启新的一批，只保留所选架构的产物。

```powershell
pwsh -NoProfile -File scripts/package/windows.ps1 -Arch x64
pwsh -NoProfile -File scripts/package/macos.ps1 -Arch arm64
```

## macOS 主机

```powershell
pwsh -NoProfile -File scripts/package/macos.ps1
```

按本机 Rust 工具链架构构建，部署目标为 macOS 12。原生安装包为 DMG，Windows 交叉构建的安装包为 ZIP。两种构建均生成便携 ZIP。默认使用临时签名，正式签名可通过 `WAVELEAF_SIGN_IDENTITY` 指定。分发前另行完成公证和目标系统实测。

## 内嵌字体

使用 `node scripts/package/font.mjs` 离线校验 [分组压缩的完整字体](../assets/LXGWWenKai-Regular.packed.br)。程序启动时在一个字体缓冲区内还原字形。详见[构建说明](build.md#资源与局部刷新)。

**升级验证**　欢迎页先检查默认目录和系统登记，自选路径也要验证安装记录和程序文件。写入前取得安装锁并完整复查，检测超时则不写入。同版本、降级、多份安装、架构不符时均不能覆盖。向导只会在用户确认后关闭已核对路径和启动身份的进程。升级程序先在同卷暂存并校验，切换时保留原文件，提交失败会尝试恢复。测试使用隔离目录，检查更新成功、取消、替换冲突、提交失败和另一份同名程序仍在运行的情况。

## 源码与清单

```powershell
pwsh -NoProfile -File scripts/package/bundle-source.ps1 -SourceOnly
pwsh -NoProfile -File scripts/package/verify-release.ps1 -SourceOnly
```

这两个命令只在 `target/source/` 生成或校验源码 ZIP 和单项 SHA-256 清单。源包以 `waveleaf/` 为顶层目录，包含根说明、许可证、源码地图、文档与插图、构建脚本、锁文件、语言表、字体、图像和许可声明。文件选择见 [release.ps1](../scripts/lib/release.ps1)，与 Git 跟踪状态无关。校验会逐项与当前工作树比对。

确认五个目标都来自当前源码后，运行 `pwsh -NoProfile -File scripts/package/bundle-source.ps1` 可重建 `dist/` 中的源码包和完整清单。随后用 `pwsh -NoProfile -File scripts/package/verify-release.ps1` 复验。仅需更新现有整套产物的摘要时，可在复验命令后加 `-WriteHashes`。
