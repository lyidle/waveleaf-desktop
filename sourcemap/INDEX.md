# 听澜 · 源码地图

[项目首页](../README.md) · [协作规则](../AGENTS.md) · [构建与验证](../docs/build.md) · [地图维护](#更新与校验)

## 功能入口

按任务查找相关入口。带函数名的链接直接指向声明行，完整相对路径见[路径索引](#路径索引)。

| 职责 | 入口与相关实现 |
| --- | --- |
| 启动与配置 | [`main::start`](../src/main.rs#L37) · [`main::check_window`](../src/main.rs#L28) · [`storage::data_dir`](../src/storage/mod.rs#L38) · [`storage::open`](../src/storage/mod.rs#L99) · [`ui::run`](../src/ui/mod.rs#L87) |
| 窗口与键盘 | [`ui/shell::keyboard`](../src/ui/shell.rs#L461) · [`ui/browser::browser`](../src/ui/browser.rs#L101) · [`ui/library::locate`](../src/ui/library.rs#L361) |
| 添加目录与标签缓存 | [`ui/library::add_roots`](../src/ui/library.rs#L281) · [`storage/library::scan`](../src/storage/library.rs#L172) · [`ui/library::accept_scan`](../src/ui/library.rs#L210) |
| 搜索、收藏与最近播放 | [`ui/library::filter`](../src/ui/library.rs#L110) · [`ui/library::favorite`](../src/ui/library.rs#L381) · [`domain/config::remember`](../src/domain/config.rs#L96) |
| 排序与首字母拖动 | [`ui/library/index::order_rows`](../src/ui/library/index.rs#L95) · [`ui/browser/navigation::navigation`](../src/ui/browser/navigation.rs#L10) · [`ui/library/index::jump_to_section`](../src/ui/library/index.rs#L156) |
| 播放队列与切歌 | [`ui/transport::play_in_view`](../src/ui/transport.rs#L137) · [`domain/queue::advance`](../src/domain/queue.rs#L50) · [`ui/transport::on_audio`](../src/ui/transport.rs#L222) |
| 解码、时长与输出 | [`audio::run`](../src/audio/mod.rs#L196) · [`audio/length::available_ms`](../src/audio/length.rs#L94) · [`audio/output::open`](../src/audio/output.rs#L160) |
| 播放进度与局部刷新 | [`ui/regions::refresh_position`](../src/ui/regions.rs#L90) · [`ui/regions::displayed_position`](../src/ui/regions.rs#L82) · [`ui/player::timeline`](../src/ui/player.rs#L248) |
| 底栏、封面与歌词 | [`ui/player::player`](../src/ui/player.rs#L213) · [`ui/artwork::artwork`](../src/ui/artwork.rs#L261) · [`ui/player/lyrics::read`](../src/ui/player/lyrics.rs#L22) |
| 音频设备与重连 | [`audio/output::devices`](../src/audio/output.rs#L51) · [`audio/output::resume`](../src/audio/output.rs#L88) · [`audio/meter::current`](../src/audio/meter.rs#L41) · [`audio::failed_seek`](../src/audio/mod.rs#L163) |
| 设置保存与高频操作 | [`storage::save_playback`](../src/storage/mod.rs#L144) · [`storage/writer::enqueue`](../src/storage/writer.rs#L111) · [`storage/writer::sync`](../src/storage/writer.rs#L130) |
| 设备与登录项 | [`ui/settings::choose_output`](../src/ui/settings.rs#L115) · [`ui/settings::choose_login`](../src/ui/settings.rs#L63) · [`src/platform/login.rs`](../src/platform/login.rs) |
| 保存与更改数据目录 | [`storage/files::save_file`](../src/storage/files.rs#L7) · [`storage/location::relocate`](../src/storage/location.rs#L101) · [`storage/location::resolve`](../src/storage/location.rs#L37) |
| 外观与配色交换 | [`ui/appearance::appearance`](../src/ui/appearance/mod.rs#L373) · [`src/ui/appearance/picker.rs`](../src/ui/appearance/picker.rs) · [`domain/themes::import`](../src/domain/themes.rs#L241) |
| 内嵌字体与字形还原 | [`ui/font::expand`](../src/ui/font.rs#L43) · [`ui/font/glyphs::restore`](../src/ui/font/glyphs.rs#L25) · [`src/packed.rs`](../src/packed.rs) · [`scripts/lib/font-pack.mjs`](../scripts/lib/font-pack.mjs) · [`scripts/package/font.mjs`](../scripts/package/font.mjs) |
| 语言、图标与许可 | [`build::main`](../build.rs#L96) · [`i18n/build::generate`](../src/i18n/build.rs#L39) · [`platform/notices::export`](../src/platform/notices.rs#L29) |
| 安装启动器 | [`installer/bootstrap::unpack`](../src/installer/bootstrap.rs#L23) · [`installer/mac_entry::install`](../src/installer/mac_entry.rs#L16) · [`installer/wizard::show`](../src/installer/wizard.rs#L70) |
| 系统托盘与首次关闭 | [`ui/lifecycle::install`](../src/ui/lifecycle.rs#L60) · [`ui/lifecycle::close_requested`](../src/ui/lifecycle.rs#L130) · [`ui/tray::hide`](../src/ui/tray.rs#L196) · [`ui/tray::show`](../src/ui/tray.rs#L229) |
| 可编辑路径与安装结果 | [`src/ui/path_field.rs`](../src/ui/path_field.rs) · [`installer/wizard/paths::editor`](../src/installer/wizard/paths.rs#L227) · [`installer/wizard/paths::folder`](../src/installer/wizard/paths.rs#L313) |
| 识别已有安装和目录冲突 | [`installer/wizard/installations::check_destination`](../src/installer/wizard/installations.rs#L175) · [`installer/discovery::scan`](../src/installer/discovery.rs#L107) · [`installer/discovery/windows::registered`](../src/installer/discovery/windows.rs#L34) · [`installer/discovery/macos::registered`](../src/installer/discovery/macos.rs#L21) |
| 原位升级与版本保护 | [`installer/wizard/installations::upgrade_candidate`](../src/installer/wizard/installations.rs#L66) · [`installer/discovery::verified_scan`](../src/installer/discovery.rs#L111) · [`installer/maintenance::upgrade`](../src/installer/maintenance.rs#L66) · [`installer/deploy/upgrade::upgrade_with`](../src/installer/deploy/upgrade.rs#L103) · [`installer/deploy/upgrade/switch::switch`](../src/installer/deploy/upgrade/switch.rs#L189) · [`installer/windows::prepare_upgrade`](../src/installer/windows.rs#L101) |
| 运行中确认与退出 | [`installer/wizard/removal::await_exit`](../src/installer/wizard/removal.rs#L180) · [`src/installer/running.rs`](../src/installer/running.rs) · [`installer/running/windows::force_close`](../src/installer/running/windows.rs#L160) · [`installer/running/macos::force_close`](../src/installer/running/macos.rs#L312) |
| 卸载入口与清理归属 | [`scripts/lib/uninstall.rs`](../scripts/lib/uninstall.rs) · [`installer/mac_launch::uninstall`](../src/installer/mac_launch.rs#L45) · [`installer/cleanup::prepare`](../src/installer/cleanup.rs#L257) · [`src/installer/remove_task.ps1`](../src/installer/remove_task.ps1) |
| 安装与卸载 | [`installer/deploy::install`](../src/installer/deploy.rs#L123) · [`installer/integration::apply`](../src/installer/integration.rs#L62) · [`installer/deploy::uninstall`](../src/installer/deploy.rs#L239) |
| 开发与原生界面验收 | [`scripts/dev.ps1`](../scripts/dev.ps1) · [`scripts/check/smoke.ps1`](../scripts/check/smoke.ps1) · [`ui/qa::screens`](../src/ui/qa.rs#L103) · [`scripts/check/portable.ps1`](../scripts/check/portable.ps1) |
| 打包与复验 | [`scripts/package/all.ps1`](../scripts/package/all.ps1) · [`scripts/package/bundle-source.ps1`](../scripts/package/bundle-source.ps1) · [`scripts/package/verify-release.ps1`](../scripts/package/verify-release.ps1) |
| 源码选取与清单 | [`scripts/lib/release.ps1::Get-WaveleafSourceFiles`](../scripts/lib/release.ps1#L21) · [`scripts/lib/release.ps1::Test-WaveleafReleaseHashes`](../scripts/lib/release.ps1#L113) |

## 回归测试

| 场景 | 测试函数 |
| --- | --- |
| 关闭选择与菜单图标 | [`closing_asks_once_and_cancel_keeps_the_decision_open`](../src/ui/mod.rs#L299) |
| 路径草稿与完成页只读 | [`setup_paths_keep_drafts_and_finish_readonly`](../src/installer/wizard/paths.rs#L346) |
| 升级、配置保留与回滚 | [`only_a_single_older_copy_offers_upgrade_and_cancel_keeps_it`](../src/installer/wizard/installations.rs#L221) |
| 已有安装和运行保护 | [`default_registered_and_typed_paths_use_the_same_files`](../src/installer/discovery/tests.rs#L145) |
| 选择清理与保护音频 | [`default_keeps_profiles_and_opt_in_deletes_only_validated_app_files`](../src/installer/cleanup/tests.rs#L54) |
| 缩放、拖动与定位 | [`library_navigation`](../src/ui/browser/tests.rs#L6) |
| 长列表正序与倒序 | [`long_library_jumps_to_first_visible_row_in_either_direction`](../src/ui/library/index.rs#L235) |
| 曲库热扫与索引复用 | [`warm_scan_keeps_the_5000_track_index_untouched`](../src/storage/library.rs#L396) |
| 进度更新与歌词换行 | [`position_refreshes_only_the_timeline_and_changed_lyrics`](../src/ui/transport.rs#L408) |
| 共享封面与重新扫描 | [`directory_cover_is_shared_and_rescan_picks_up_replacement_and_removal`](../src/ui/artwork.rs#L375) |
| 字体逐字节还原 | [`original_regular_face_unchanged`](../src/ui/font.rs#L95) |
| 队列与随机播放 | [`shuffle_is_reversible_and_keeps_current`](../src/domain/queue.rs#L119) |
| 歌词与时间偏移 | [`repeated_timestamps_offset_and_translation`](../src/ui/player/lyrics.rs#L137) |
| 断线时跳转 | [`failed_seek_keeps_position_and_cannot_play_without_an_output`](../src/audio/tests.rs#L49) |
| 同名输出设备 | [`duplicate_adapters_keep_the_chosen_label_or_leave_it_unavailable`](../src/audio/output.rs#L233) |
| 高频更新与关窗保存 | [`blocked_write_keeps_only_the_latest_pending_playback`](../src/storage/writer.rs#L162) |
| 换设备与暂停 | [`switch_output_preserves_track_pause_and_gain`](../src/audio/tests.rs#L171) |
| 更换数据目录 | [`move_data_keeps_source_and_only_switches_on_success`](../src/storage/location.rs#L283) |
| 登录项归属 | [`login_options_are_local_to_one_install`](../src/platform/login.rs#L188) |

## 路径索引

| 目录 | 文件 |
| --- | --- |
| `./` | [`Cargo.lock`](../Cargo.lock) · [`Cargo.toml`](../Cargo.toml) · [`build.rs`](../build.rs) |
| `locales/` | [`appearance.tsv`](../locales/appearance.tsv) · [`core.tsv`](../locales/core.tsv) · [`errors.tsv`](../locales/errors.tsv) · [`index.tsv`](../locales/index.tsv) · [`installer.tsv`](../locales/installer.tsv) · [`languages.tsv`](../locales/languages.tsv) · [`launcher.tsv`](../locales/launcher.tsv) · [`music.tsv`](../locales/music.tsv) · [`settings.tsv`](../locales/settings.tsv) · [`tray.tsv`](../locales/tray.tsv) |
| `scripts/check/` | [`locales.mjs`](../scripts/check/locales.mjs) · [`portable.ps1`](../scripts/check/portable.ps1) · [`smoke.ps1`](../scripts/check/smoke.ps1) |
| `scripts/` | [`dev.ps1`](../scripts/dev.ps1) |
| `scripts/lib/` | [`apple-cross.ps1`](../scripts/lib/apple-cross.ps1) · [`build-tools.ps1`](../scripts/lib/build-tools.ps1) · [`build-uninstall.rs`](../scripts/lib/build-uninstall.rs) · [`catalog.mjs`](../scripts/lib/catalog.mjs) · [`embedded.mjs`](../scripts/lib/embedded.mjs) · [`font-pack.mjs`](../scripts/lib/font-pack.mjs) · [`mac-archive.mjs`](../scripts/lib/mac-archive.mjs) · [`mac-bundle.mjs`](../scripts/lib/mac-bundle.mjs) · [`mac-imports.json`](../scripts/lib/mac-imports.json) · [`mac-link.rs`](../scripts/lib/mac-link.rs) · [`mac-resources.mjs`](../scripts/lib/mac-resources.mjs) · [`mac-signature.mjs`](../scripts/lib/mac-signature.mjs) · [`mac-tools.psm1`](../scripts/lib/mac-tools.psm1) · [`mac-types.mjs`](../scripts/lib/mac-types.mjs) · [`release-flags.mjs`](../scripts/lib/release-flags.mjs) · [`release.ps1`](../scripts/lib/release.ps1) · [`uninstall.rs`](../scripts/lib/uninstall.rs) · [`windows-payload.mjs`](../scripts/lib/windows-payload.mjs) · [`windows-tools.ps1`](../scripts/lib/windows-tools.ps1) · [`windows-verify.mjs`](../scripts/lib/windows-verify.mjs) |
| `scripts/package/` | [`all.ps1`](../scripts/package/all.ps1) · [`artwork.mjs`](../scripts/package/artwork.mjs) · [`bundle-source.ps1`](../scripts/package/bundle-source.ps1) · [`font.mjs`](../scripts/package/font.mjs) · [`macos.ps1`](../scripts/package/macos.ps1) · [`notices.mjs`](../scripts/package/notices.mjs) · [`verify-native.mjs`](../scripts/package/verify-native.mjs) · [`verify-release.ps1`](../scripts/package/verify-release.ps1) · [`windows.ps1`](../scripts/package/windows.ps1) |
| `src/audio/` | [`length.rs`](../src/audio/length.rs) · [`meter.rs`](../src/audio/meter.rs) · [`mod.rs`](../src/audio/mod.rs) · [`output.rs`](../src/audio/output.rs) · [`tests.rs`](../src/audio/tests.rs) |
| `src/domain/` | [`color.rs`](../src/domain/color.rs) · [`config.rs`](../src/domain/config.rs) · [`mod.rs`](../src/domain/mod.rs) · [`queue.rs`](../src/domain/queue.rs) · [`themes.rs`](../src/domain/themes.rs) |
| `src/i18n/` | [`build.rs`](../src/i18n/build.rs) · [`common.rs`](../src/i18n/common.rs) · [`launcher.rs`](../src/i18n/launcher.rs) · [`message.rs`](../src/i18n/message.rs) · [`mod.rs`](../src/i18n/mod.rs) |
| `src/installer/` | [`bootstrap.rs`](../src/installer/bootstrap.rs) · [`cleanup.rs`](../src/installer/cleanup.rs) · [`deploy.rs`](../src/installer/deploy.rs) · [`discovery.rs`](../src/installer/discovery.rs) · [`files.rs`](../src/installer/files.rs) · [`finish.ps1`](../src/installer/finish.ps1) · [`integration.rs`](../src/installer/integration.rs) · [`launch.rs`](../src/installer/launch.rs) · [`links.ps1`](../src/installer/links.ps1) · [`mac_bundle.rs`](../src/installer/mac_bundle.rs) · [`mac_entry.rs`](../src/installer/mac_entry.rs) · [`mac_install.rs`](../src/installer/mac_install.rs) · [`mac_launch.rs`](../src/installer/mac_launch.rs) · [`maintenance.rs`](../src/installer/maintenance.rs) · [`mod.rs`](../src/installer/mod.rs) · [`remove_task.ps1`](../src/installer/remove_task.ps1) · [`running.rs`](../src/installer/running.rs) · [`windows.rs`](../src/installer/windows.rs) · [`wizard.rs`](../src/installer/wizard.rs) |
| `src/installer/cleanup/` | [`tests.rs`](../src/installer/cleanup/tests.rs) |
| `src/installer/deploy/` | [`upgrade.rs`](../src/installer/deploy/upgrade.rs) |
| `src/installer/deploy/upgrade/` | [`switch.rs`](../src/installer/deploy/upgrade/switch.rs) · [`tests.rs`](../src/installer/deploy/upgrade/tests.rs) |
| `src/installer/discovery/` | [`macos.rs`](../src/installer/discovery/macos.rs) · [`tests.rs`](../src/installer/discovery/tests.rs) · [`windows.rs`](../src/installer/discovery/windows.rs) |
| `src/installer/mac_install/` | [`tests.rs`](../src/installer/mac_install/tests.rs) |
| `src/installer/running/` | [`macos.rs`](../src/installer/running/macos.rs) · [`windows.rs`](../src/installer/running/windows.rs) |
| `src/installer/wizard/` | [`installations.rs`](../src/installer/wizard/installations.rs) · [`language.rs`](../src/installer/wizard/language.rs) · [`paths.rs`](../src/installer/wizard/paths.rs) · [`removal.rs`](../src/installer/wizard/removal.rs) |
| `src/` | [`main.rs`](../src/main.rs) · [`packed.rs`](../src/packed.rs) |
| `src/packed/` | [`pe.rs`](../src/packed/pe.rs) |
| `src/platform/` | [`login.ps1`](../src/platform/login.ps1) · [`login.rs`](../src/platform/login.rs) · [`mod.rs`](../src/platform/mod.rs) · [`notices.rs`](../src/platform/notices.rs) |
| `src/storage/` | [`files.rs`](../src/storage/files.rs) · [`library.rs`](../src/storage/library.rs) · [`location.rs`](../src/storage/location.rs) · [`mod.rs`](../src/storage/mod.rs) · [`writer.rs`](../src/storage/writer.rs) |
| `src/ui/appearance/` | [`mod.rs`](../src/ui/appearance/mod.rs) · [`palette.rs`](../src/ui/appearance/palette.rs) · [`picker.rs`](../src/ui/appearance/picker.rs) |
| `src/ui/` | [`artwork.rs`](../src/ui/artwork.rs) · [`browser.rs`](../src/ui/browser.rs) · [`font.rs`](../src/ui/font.rs) · [`library.rs`](../src/ui/library.rs) · [`lifecycle.rs`](../src/ui/lifecycle.rs) · [`mod.rs`](../src/ui/mod.rs) · [`path_field.rs`](../src/ui/path_field.rs) · [`player.rs`](../src/ui/player.rs) · [`qa.rs`](../src/ui/qa.rs) · [`regions.rs`](../src/ui/regions.rs) · [`settings.rs`](../src/ui/settings.rs) · [`shell.rs`](../src/ui/shell.rs) · [`style.rs`](../src/ui/style.rs) · [`transport.rs`](../src/ui/transport.rs) · [`tray.rs`](../src/ui/tray.rs) · [`widgets.rs`](../src/ui/widgets.rs) |
| `src/ui/browser/` | [`navigation.rs`](../src/ui/browser/navigation.rs) · [`tests.rs`](../src/ui/browser/tests.rs) |
| `src/ui/font/` | [`glyphs.rs`](../src/ui/font/glyphs.rs) |
| `src/ui/library/` | [`index.rs`](../src/ui/library/index.rs) |
| `src/ui/player/` | [`lyrics.rs`](../src/ui/player/lyrics.rs) |

## 更新与校验

在项目根目录使用 Node.js，无需安装 npm 依赖。入口和职责维护在 [map.mjs](map.mjs) 中，生成的 `INDEX.md` 使用大写文件名。

```powershell
node sourcemap/map.mjs update
node sourcemap/map.mjs check
```

`update` 仅写入本页。`check` 只读，核对路径、文件名大小写、入口声明和生成结果。职责描述需随业务变化人工复核。

路径索引覆盖根构建文件、`src/` 中的 Rust 与 PowerShell、`locales/` 语言表及 `scripts/` 构建和检查工具。资源收集规则见 [release.ps1](../scripts/lib/release.ps1)。
