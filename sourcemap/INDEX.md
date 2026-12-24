# 听澜 · 源码地图

[项目首页](../README.md) · [协作规则](../AGENTS.md) · [构建与验证](../docs/build.md) · [地图维护](#更新与校验)

## 功能入口

按任务查找相关入口。带函数名的链接直接指向声明行，完整相对路径见[路径索引](#路径索引)。

| 职责 | 入口与相关实现 |
| --- | --- |
| 启动与配置 | [`main::start`](../src/main.rs#L44) · [`main::check_window`](../src/main.rs#L35) · [`storage::data_dir`](../src/storage/mod.rs#L45) · [`storage::open`](../src/storage/mod.rs#L122) · [`ui::run`](../src/ui/mod.rs#L120) |
| 异常报告与运行日志 | [`incident::init`](../src/incident.rs#L79) · [`src/native_report.rs`](../src/native_report.rs) · [`ui/failure::interrupted`](../src/ui/failure.rs#L27) · [`ui/message::display`](../src/ui/message.rs#L15) · [`storage/diagnostics::export`](../src/storage/diagnostics.rs#L109) |
| 局部与全局快捷键 | [`src/domain/shortcuts.rs`](../src/domain/shortcuts.rs) · [`ui/shortcuts::shortcut`](../src/ui/shortcuts.rs#L354) · [`ui/native_keys::replace`](../src/ui/native_keys.rs#L35) · [`ui/native_keys::reconcile`](../src/ui/native_keys.rs#L80) |
| 弹出菜单与文件选择 | [`ui/popup::open`](../src/ui/popup.rs#L319) · [`ui/picker::pick`](../src/ui/picker.rs#L57) · [`src/ui/popup/tests.rs`](../src/ui/popup/tests.rs) · [`src/ui/picker/flow.rs`](../src/ui/picker/flow.rs) |
| 窗口与键盘 | [`ui/shell::keyboard`](../src/ui/shell.rs#L473) · [`ui/browser::browser`](../src/ui/browser.rs#L135) · [`ui/library::locate`](../src/ui/library.rs#L559) |
| 打开方式与选中项目 | [`ui/settings::general`](../src/ui/settings.rs#L304) · [`ui/library::click_item`](../src/ui/library.rs#L479) · [`src/ui/browser/groups.rs`](../src/ui/browser/groups.rs) · [`src/ui/browser/statistics.rs`](../src/ui/browser/statistics.rs) · [`src/ui/player/bar.rs`](../src/ui/player/bar.rs) |
| 添加目录与标签缓存 | [`ui/library::add_roots`](../src/ui/library.rs#L417) · [`storage/library::run`](../src/storage/library.rs#L286) · [`storage/tag_index::publish`](../src/storage/tag_index.rs#L63) · [`ui/library::accept_scan`](../src/ui/library.rs#L329) |
| 搜索、收藏与最近播放 | [`ui/library::filter`](../src/ui/library.rs#L199) · [`ui/library::favorite`](../src/ui/library.rs#L579) · [`domain/config::remember`](../src/domain/config.rs#L178) |
| 排序与首字母拖动 | [`ui/browser/toolbar::sort_menu`](../src/ui/browser/toolbar.rs#L203) · [`ui/library/sorting::sort_tracks`](../src/ui/library/sorting.rs#L46) · [`ui/library/sorting::sort_groups`](../src/ui/library/sorting.rs#L112) · [`ui/browser/navigation::navigation`](../src/ui/browser/navigation.rs#L15) · [`ui/library/index::jump_to_section`](../src/ui/library/index.rs#L172) |
| 自定义拖动与换位动画 | [`ui/flip::offset`](../src/ui/flip.rs#L68) · [`ui/browser/reorder::hover_slot`](../src/ui/browser/reorder.rs#L220) · [`ui/browser/reorder::reorder_view`](../src/ui/browser/reorder.rs#L260) · [`ui/browser/tests::custom_drag_reverses_live_then_persists_in_each_scope`](../src/ui/browser/tests.rs#L299) |
| 艺术家、专辑与歌单 | [`ui/library/collections::rebuild_collections`](../src/ui/library/collections.rs#L140) · [`src/ui/browser/groups.rs`](../src/ui/browser/groups.rs) · [`src/domain/catalog.rs`](../src/domain/catalog.rs) · [`ui/actions::group_menu`](../src/ui/actions.rs#L149) |
| 曲目信息与批量操作 | [`ui/actions::song_menu`](../src/ui/actions.rs#L135) · [`ui/actions/information::information`](../src/ui/actions/information.rs#L76) · [`ui/actions/files::complete_batch`](../src/ui/actions/files.rs#L262) · [`storage/operations::batch`](../src/storage/operations.rs#L72) |
| 收听统计与排行榜 | [`domain/listening::add_at`](../src/domain/listening.rs#L134) · [`ui/browser/statistics::stats`](../src/ui/browser/statistics.rs#L116) · [`src/ui/browser/statistics/charts.rs`](../src/ui/browser/statistics/charts.rs) · [`ui/browser/statistics/palette::format_slots`](../src/ui/browser/statistics/palette.rs#L64) · [`ui/browser::time_span`](../src/ui/browser.rs#L15) · [`ui/transport::listened`](../src/ui/transport.rs#L254) |
| 音频可读性与缓存 | [`storage/library::five_playable_partial_files_are_not_decode_failures`](../src/storage/library.rs#L635) · [`src/audio/length.rs`](../src/audio/length.rs) · [`audio/tests::seek_matrix`](../src/audio/tests.rs#L320) |
| 播放队列与切歌 | [`ui/transport::play_in_view`](../src/ui/transport.rs#L154) · [`domain/queue::advance`](../src/domain/queue.rs#L109) · [`ui/transport::on_audio`](../src/ui/transport.rs#L296) |
| 解码、时长与输出 | [`audio::run`](../src/audio/mod.rs#L247) · [`audio/length::available_ms`](../src/audio/length.rs#L94) · [`audio/output::open`](../src/audio/output.rs#L182) |
| 播放进度与局部刷新 | [`ui/regions::refresh_position`](../src/ui/regions.rs#L88) · [`ui/regions::displayed_position`](../src/ui/regions.rs#L80) · [`ui/player::timeline`](../src/ui/player.rs#L330) |
| 系统媒体卡片与远程控制 | [`ui/media::install`](../src/ui/media.rs#L116) · [`src/ui/media/windows.rs`](../src/ui/media/windows.rs) · [`src/ui/media/macos.rs`](../src/ui/media/macos.rs) · [`ui/qa/system::verify_controls`](../src/ui/qa/system.rs#L396) |
| 歌词定位与时间输入 | [`src/ui/player/verse.rs`](../src/ui/player/verse.rs) · [`ui/player/time::parse_time`](../src/ui/player/time.rs#L6) · [`src/ui/player/desktop/controls.rs`](../src/ui/player/desktop/controls.rs) |
| 底栏、封面与歌词 | [`ui/player::player`](../src/ui/player.rs#L263) · [`ui/artwork::artwork`](../src/ui/artwork.rs#L313) · [`ui/player/lyrics::read`](../src/ui/player/lyrics.rs#L211) |
| 底栏浮层与固定状态 | [`ui/player/bar::player_pointer`](../src/ui/player/bar.rs#L189) · [`ui/player/bar::flyout`](../src/ui/player/bar.rs#L346) · [`ui/player/bar::toggle_queue`](../src/ui/player/bar.rs#L100) |
| 播放器歌词设置与播放页快捷调整 | [`ui/player/lyric_style::player_lyrics_settings`](../src/ui/player/lyric_style.rs#L107) · [`ui/player/lyric_style::lyric_controls`](../src/ui/player/lyric_style.rs#L137) · [`ui/player/verse::timed_lyrics`](../src/ui/player/verse.rs#L79) · [`ui/player/bar::flyout`](../src/ui/player/bar.rs#L346) |
| 歌词配色库与明暗同步 | [`domain/config::set_caption_mode`](../src/domain/config.rs#L124) · [`domain/lyrics::save_theme`](../src/domain/lyrics.rs#L387) · [`domain/lyrics::import_themes`](../src/domain/lyrics.rs#L434) · [`ui/appearance/library::view`](../src/ui/appearance/library.rs#L224) · [`ui/settings/captions/palette::edit_caption`](../src/ui/settings/captions/palette.rs#L169) |
| 桌面歌词与排版预览 | [`src/domain/lyrics.rs`](../src/domain/lyrics.rs) · [`ui/settings/captions::desktop_settings`](../src/ui/settings/captions.rs#L47) · [`ui/player/desktop::toggle_desktop`](../src/ui/player/desktop.rs#L134) · [`src/ui/player/desktop/native.rs`](../src/ui/player/desktop/native.rs) · [`ui/player/desktop/paint::caption`](../src/ui/player/desktop/paint.rs#L75) |
| 均衡器与输出绑定 | [`domain/equalizer::chain_for`](../src/domain/equalizer.rs#L176) · [`audio/tone::calculate`](../src/audio/tone.rs#L96) · [`audio/tone::attach`](../src/audio/tone.rs#L230) · [`src/audio/tone/tests.rs`](../src/audio/tone/tests.rs) · [`ui/player/bar/equalizer::eq_body`](../src/ui/player/bar/equalizer.rs#L117) · [`src/ui/player/bar/equalizer/plot.rs`](../src/ui/player/bar/equalizer/plot.rs) · [`src/ui/player/bar/equalizer/profiles.rs`](../src/ui/player/bar/equalizer/profiles.rs) · [`storage/profile::save_equalizer`](../src/storage/profile.rs#L110) |
| 音频设备与重连 | [`audio/output::devices`](../src/audio/output.rs#L52) · [`audio/output::resume`](../src/audio/output.rs#L102) · [`audio/meter::current`](../src/audio/meter.rs#L41) · [`audio::failed_seek`](../src/audio/mod.rs#L210) |
| 歌曲编号、添加时间与收听统计 | [`storage/database::write`](../src/storage/database.rs#L63) · [`storage/profile::load`](../src/storage/profile.rs#L202) · [`storage/profile::move_paths`](../src/storage/profile.rs#L282) · [`storage/profile::counts`](../src/storage/profile.rs#L356) · [`storage/profile::moves_remap_order_favorites_and_statistics_in_one_commit`](../src/storage/profile.rs#L502) |
| 空间管理与缓存释放 | [`ui/settings/storage::space_panel`](../src/ui/settings/storage.rs#L219) · [`ui/settings/storage::manage_storage`](../src/ui/settings/storage.rs#L158) · [`storage/database::measure`](../src/storage/database.rs#L111) · [`storage/database::clear_metadata`](../src/storage/database.rs#L136) |
| 设置保存与高频操作 | [`storage::save_playback`](../src/storage/mod.rs#L173) · [`storage/writer::enqueue`](../src/storage/writer.rs#L113) · [`storage/writer::sync`](../src/storage/writer.rs#L133) |
| 设备与登录项 | [`ui/settings::choose_output`](../src/ui/settings.rs#L80) · [`ui/settings::choose_login`](../src/ui/settings.rs#L25) · [`src/platform/login.rs`](../src/platform/login.rs) |
| 保存与更改数据目录 | [`storage/files::save_file`](../src/storage/files.rs#L7) · [`storage/location::relocate`](../src/storage/location.rs#L103) · [`storage/location::resolve`](../src/storage/location.rs#L38) |
| 外观与配色交换 | [`ui/appearance::appearance`](../src/ui/appearance/mod.rs#L326) · [`src/ui/appearance/picker.rs`](../src/ui/appearance/picker.rs) · [`domain/themes::import`](../src/domain/themes.rs#L171) |
| 主题与扩散动画 | [`domain/tones::palette`](../src/domain/tones.rs#L15) · [`ui/swatch::color_popover`](../src/ui/swatch.rs#L209) · [`ui/swatch/fields::color_input`](../src/ui/swatch/fields.rs#L140) · [`ui/appearance/picker::color_tracks`](../src/ui/appearance/picker.rs#L121) · [`ui/reveal::begin_reveal`](../src/ui/reveal.rs#L112) · [`ui/reveal/samples::rapid_switch`](../src/ui/reveal/samples.rs#L7) · [`src/ui/motion.rs`](../src/ui/motion.rs) |
| 配置导入与导出 | [`domain/transfer::prepare`](../src/domain/transfer.rs#L181) · [`ui/settings/transfer::apply_payload`](../src/ui/settings/transfer.rs#L103) · [`ui/shortcuts::replace_config`](../src/ui/shortcuts.rs#L103) |
| 系统字体与内嵌资源 | [`ui/font::init`](../src/ui/font.rs#L19) · [`src/packed.rs`](../src/packed.rs) |
| 窗口控件、动画与手动输入 | [`src/ui/style/caption.rs`](../src/ui/style/caption.rs) · [`src/ui/style/resize.rs`](../src/ui/style/resize.rs) · [`ui/style/segments::segments`](../src/ui/style/segments.rs#L51) · [`ui/style/number::number`](../src/ui/style/number.rs#L29) |
| 插件中心与歌词配色订阅 | [`ui/settings/plugins::plugin_page`](../src/ui/settings/plugins.rs#L258) · [`src/ui/settings/plugins/card.rs`](../src/ui/settings/plugins/card.rs) · [`src/domain/plugins/registry.rs`](../src/domain/plugins/registry.rs) · [`src/domain/plugins/source.rs`](../src/domain/plugins/source.rs) · [`src/domain/plugins/action.rs`](../src/domain/plugins/action.rs) · [`plugins/catalog.tsv`](../plugins/catalog.tsv) · [`scripts/check/plugins.mjs`](../scripts/check/plugins.mjs) |
| Linux 窗口、托盘与播放键 | [`src/linux.rs`](../src/linux.rs) · [`src/linux/desktop_entry.rs`](../src/linux/desktop_entry.rs) · [`src/ui/tray/linux.rs`](../src/ui/tray/linux.rs) · [`src/ui/media/linux/mod.rs`](../src/ui/media/linux/mod.rs) · [`src/ui/media/linux/player.rs`](../src/ui/media/linux/player.rs) · [`src/ui/player/desktop/native/linux.rs`](../src/ui/player/desktop/native/linux.rs) · [`scripts/package/linux.mjs`](../scripts/package/linux.mjs) |
| 鸿蒙电脑、原生播放器与歌词 | [`harmony/entry/src/main/ets/pages/Index.ets`](../harmony/entry/src/main/ets/pages/Index.ets) · [`harmony/entry/src/main/ets/pages/Player.ets`](../harmony/entry/src/main/ets/pages/Player.ets) · [`harmony/entry/src/main/ets/pages/Plugins.ets`](../harmony/entry/src/main/ets/pages/Plugins.ets) · [`harmony/core/src/product.rs`](../harmony/core/src/product.rs) · [`harmony/core/src/lrc.rs`](../harmony/core/src/lrc.rs) · [`harmony/build.sh`](../harmony/build.sh) |
| 语言、图标与许可 | [`build::main`](../build.rs#L101) · [`i18n/build::generate`](../src/i18n/build.rs#L39) · [`platform/notices::export`](../src/platform/notices.rs#L29) |
| 安装启动器 | [`installer/bootstrap::unpack`](../src/installer/bootstrap.rs#L25) · [`installer/mac_entry::install`](../src/installer/mac_entry.rs#L19) · [`installer/wizard::show`](../src/installer/wizard.rs#L70) |
| 主题色图标、开始菜单和任务栏固定项 | [`ui/tray/badge::sync`](../src/ui/tray/badge.rs#L98) · [`ui/tray/badge/windows/locations::roots`](../src/ui/tray/badge/windows/locations.rs#L36) · [`ui/tray/badge/windows::refresh`](../src/ui/tray/badge/windows.rs#L176) · [`storage/desktop_icons::store`](../src/storage/desktop_icons.rs#L48) · [`storage/desktop_icons::release`](../src/storage/desktop_icons.rs#L61) · [`ui/tray/badge/macos::refresh`](../src/ui/tray/badge/macos.rs#L40) |
| 系统托盘与首次关闭 | [`ui/lifecycle::install`](../src/ui/lifecycle.rs#L97) · [`ui/lifecycle::close_requested`](../src/ui/lifecycle.rs#L159) · [`ui/tray::hide`](../src/ui/tray.rs#L184) · [`ui/tray::show`](../src/ui/tray.rs#L217) · [`ui/tray/flyout::install`](../src/ui/tray/flyout.rs#L151) |
| 动效偏好、歌词换句与悬浮 | [`ui/motion::apply`](../src/ui/motion.rs#L16) · [`ui/motion::sync_system`](../src/ui/motion.rs#L24) · [`ui/player/desktop/turn::progress`](../src/ui/player/desktop/turn.rs#L34) · [`ui/player/desktop/controls::hover_frame`](../src/ui/player/desktop/controls.rs#L9) · [`ui/player/desktop/controls::toolbar`](../src/ui/player/desktop/controls.rs#L86) · [`ui/player/desktop/native::clamp_frame`](../src/ui/player/desktop/native.rs#L47) |
| 短提示与错误报告 | [`ui/message::display`](../src/ui/message.rs#L15) · [`ui/failure::spawn`](../src/ui/failure.rs#L41) · [`ui/decision::desktop_options`](../src/ui/decision.rs#L71) |
| 应用内确认与托盘退出 | [`ui/lifecycle::tray_action`](../src/ui/lifecycle.rs#L121) · [`ui/lifecycle::request_exit`](../src/ui/lifecycle.rs#L173) · [`ui/decision::open`](../src/ui/decision.rs#L176) |
| 可编辑路径与安装结果 | [`src/ui/path_field.rs`](../src/ui/path_field.rs) · [`installer/wizard/paths::editor`](../src/installer/wizard/paths.rs#L260) · [`installer/wizard/paths::folder`](../src/installer/wizard/paths.rs#L360) |
| 识别已有安装和目录冲突 | [`installer/wizard/installations::check_destination`](../src/installer/wizard/installations.rs#L182) · [`installer/discovery::scan`](../src/installer/discovery.rs#L107) · [`installer/discovery/windows::registered`](../src/installer/discovery/windows.rs#L34) · [`installer/discovery/macos::registered`](../src/installer/discovery/macos.rs#L21) |
| 原位升级与版本保护 | [`installer/wizard/installations::upgrade_candidate`](../src/installer/wizard/installations.rs#L66) · [`installer/discovery::verified_scan`](../src/installer/discovery.rs#L111) · [`installer/maintenance::upgrade`](../src/installer/maintenance.rs#L66) · [`installer/deploy/upgrade::upgrade_with`](../src/installer/deploy/upgrade.rs#L103) · [`installer/deploy/upgrade/switch::switch`](../src/installer/deploy/upgrade/switch.rs#L163) · [`installer/windows::prepare_upgrade`](../src/installer/windows.rs#L101) |
| 运行中确认与退出 | [`installer/wizard/removal::await_exit`](../src/installer/wizard/removal.rs#L180) · [`src/installer/running.rs`](../src/installer/running.rs) · [`installer/running/windows::force_close`](../src/installer/running/windows.rs#L160) · [`installer/running/macos::force_close`](../src/installer/running/macos.rs#L296) |
| 卸载入口与清理归属 | [`scripts/lib/uninstall.rs`](../scripts/lib/uninstall.rs) · [`installer/mac_launch::uninstall`](../src/installer/mac_launch.rs#L45) · [`installer/cleanup::prepare`](../src/installer/cleanup.rs#L264) · [`src/installer/remove_task.ps1`](../src/installer/remove_task.ps1) |
| 桌面快捷方式与归属 | [`installer/mac_desktop::prepare`](../src/installer/mac_desktop.rs#L127) · [`installer/mac_desktop::remove`](../src/installer/mac_desktop.rs#L143) |
| 安装与卸载 | [`installer/deploy::install`](../src/installer/deploy.rs#L144) · [`installer/integration::apply`](../src/installer/integration.rs#L62) · [`installer/deploy::uninstall`](../src/installer/deploy.rs#L269) |
| 保留数据后原位重装 | [`installer/cleanup::retained`](../src/installer/cleanup.rs#L132) · [`installer/deploy/publish::install`](../src/installer/deploy/publish.rs#L4) · [`installer/deploy/publish::a_late_collision_restores_the_staged_files_and_never_touches_user_data`](../src/installer/deploy/publish.rs#L65) |
| 命令行开发菜单与隔离验收 | [`scripts/dev.mjs`](../scripts/dev.mjs) · [`scripts/dev/menu.mjs`](../scripts/dev/menu.mjs) · [`scripts/dev/actions.mjs`](../scripts/dev/actions.mjs) · [`scripts/dev/run.mjs`](../scripts/dev/run.mjs) · [`scripts/dev/windows.mjs`](../scripts/dev/windows.mjs) · [`scripts/dev/desktop.ps1`](../scripts/dev/desktop.ps1) · [`scripts/dev/desktop.cs`](../scripts/dev/desktop.cs) · [`scripts/dev/direct.ps1`](../scripts/dev/direct.ps1) · [`scripts/dev/linux.mjs`](../scripts/dev/linux.mjs) · [`scripts/dev/test.mjs`](../scripts/dev/test.mjs) |
| Linux 验签与本机签名备份 | [`scripts/package/sign-linux.mjs`](../scripts/package/sign-linux.mjs) · [`scripts/signing/gpg.mjs`](../scripts/signing/gpg.mjs) · [`scripts/signing/backup.ps1`](../scripts/signing/backup.ps1) · [`scripts/signing/vault.ps1`](../scripts/signing/vault.ps1) · [`scripts/signing/archive.ps1`](../scripts/signing/archive.ps1) |
| 开发与原生界面验收 | [`scripts/dev.ps1`](../scripts/dev.ps1) · [`scripts/check/smoke.ps1`](../scripts/check/smoke.ps1) · [`ui/qa::screens`](../src/ui/qa.rs#L134) · [`scripts/check/portable.ps1`](../scripts/check/portable.ps1) |
| 打包与复验 | [`scripts/package/all.ps1`](../scripts/package/all.ps1) · [`scripts/lib/reset-package.ps1`](../scripts/lib/reset-package.ps1) · [`scripts/package/bundle-source.ps1`](../scripts/package/bundle-source.ps1) · [`scripts/package/verify-release.ps1`](../scripts/package/verify-release.ps1) |
| 源码选取与清单 | [`scripts/lib/release.ps1::Get-WaveleafSourceFiles`](../scripts/lib/release.ps1#L21) · [`scripts/lib/release.ps1::Test-WaveleafReleaseHashes`](../scripts/lib/release.ps1#L120) |

## 回归测试

| 场景 | 测试函数 |
| --- | --- |
| 关闭选择与菜单图标 | [`closing_asks_once_and_cancel_keeps_the_decision_open`](../src/ui/mod.rs#L590) |
| 两组快捷键清空与恢复 | [`clear_shortcuts_requires_confirmation_and_restores_both_scopes`](../src/ui/mod.rs#L404) |
| 单击、双击与回车打开 | [`artist_and_album_cards_open_once_while_folder_rows_follow_preferences`](../src/ui/browser/tests.rs#L6) |
| 托盘退出保存失败与取消 | [`tray_quit_on_write_failure_can_cancel_or_exit_without_restoring`](../src/ui/mod.rs#L630) |
| 桌面歌词透明边角与原生拖动 | [`check_popup`](../src/ui/qa/system.rs#L26) |
| 默认快捷方式与安装回滚 | [`new_install_defaults_to_desktop_and_windows_start_menu`](../src/installer/mod.rs#L182) |
| 路径草稿与完成页只读 | [`setup_paths_keep_drafts_and_finish_readonly`](../src/installer/wizard/paths.rs#L394) |
| 升级、配置保留与回滚 | [`only_a_single_older_copy_offers_upgrade_and_cancel_keeps_it`](../src/installer/wizard/installations.rs#L228) |
| 已有安装和运行保护 | [`default_registered_and_typed_paths_use_the_same_files`](../src/installer/discovery/tests.rs#L147) |
| 选择清理与保护音频 | [`default_keeps_profiles_and_opt_in_deletes_only_validated_app_files`](../src/installer/cleanup/tests.rs#L56) |
| 缩放、拖动与定位 | [`library_navigation`](../src/ui/browser/tests.rs#L115) |
| 长列表正序与倒序 | [`long_library_jumps_to_first_visible_row_in_either_direction`](../src/ui/library/index.rs#L279) |
| 曲库热扫与索引复用 | [`warm_scan_keeps_the_5000_track_index_untouched`](../src/storage/library.rs#L667) |
| 曲库排序与统计时段 | [`album_detail_and_custom_order_are_isolated_per_collection`](../src/ui/library/sorting.rs#L207) |
| 歌词浏览、归位与时间校验 | [`wheel_browses_then_recenters_and_time_entry_validates_without_losing_focus`](../src/ui/transport.rs#L571) |
| 进度更新与歌词换行 | [`position_refreshes_only_the_timeline_and_changed_lyrics`](../src/ui/transport.rs#L674) |
| 共享封面与重新扫描 | [`directory_cover_is_shared_and_rescan_picks_up_replacement_and_removal`](../src/ui/artwork.rs#L439) |
| 手动输入与动画方向 | [`partial_numbers_revert_and_bounds_allow_manual_precision`](../src/ui/style/number.rs#L141) |
| 订阅来源、错误目录与跨端调用 | [`subscriptions_pin_the_source_and_never_enable_a_new_plugin`](../src/domain/plugins/tests.rs#L4) |
| 队列与随机播放 | [`shuffle_is_reversible_and_keeps_current`](../src/domain/queue.rs#L225) |
| 歌词配色与局部重置 | [`lyric_palette_preview_stages_both_modes_and_supports_local_reset`](../src/ui/settings/captions/tests.rs#L97) |
| 播放器歌词与单色微调 | [`player_style_is_available_without_a_track_and_does_not_edit_desktop`](../src/ui/settings/captions/tests.rs#L76) |
| 歌词与时间偏移 | [`repeated_timestamps_offset_and_translation`](../src/ui/player/lyrics.rs#L241) |
| 断线时跳转 | [`failed_seek_keeps_position_and_cannot_play_without_an_output`](../src/audio/tests.rs#L56) |
| 同名输出设备 | [`duplicate_adapters_keep_the_chosen_label_or_leave_it_unavailable`](../src/audio/output.rs#L258) |
| 高频更新与关窗保存 | [`blocked_write_keeps_only_the_latest_pending_playback`](../src/storage/writer.rs#L165) |
| 换设备与暂停 | [`switch_output_preserves_track_pause_and_gain`](../src/audio/tests.rs#L178) |
| 更换数据目录 | [`move_data_keeps_source_and_only_switches_on_success`](../src/storage/location.rs#L293) |
| 登录项归属 | [`login_options_are_local_to_one_install`](../src/platform/login.rs#L197) |

## 路径索引

| 目录 | 文件 |
| --- | --- |
| `./` | [`Cargo.lock`](../Cargo.lock) · [`Cargo.toml`](../Cargo.toml) · [`build.rs`](../build.rs) |
| `harmony/` | [`build.sh`](../harmony/build.sh) |
| `harmony/core/src/` | [`ffi.rs`](../harmony/core/src/ffi.rs) · [`lib.rs`](../harmony/core/src/lib.rs) · [`lrc.rs`](../harmony/core/src/lrc.rs) · [`product.rs`](../harmony/core/src/product.rs) · [`tests.rs`](../harmony/core/src/tests.rs) |
| `harmony/entry/src/main/ets/common/` | [`Controls.ets`](../harmony/entry/src/main/ets/common/Controls.ets) · [`Core.ets`](../harmony/entry/src/main/ets/common/Core.ets) · [`Files.ets`](../harmony/entry/src/main/ets/common/Files.ets) · [`Preferences.ets`](../harmony/entry/src/main/ets/common/Preferences.ets) · [`Rows.ets`](../harmony/entry/src/main/ets/common/Rows.ets) |
| `harmony/entry/src/main/ets/entryability/` | [`EntryAbility.ets`](../harmony/entry/src/main/ets/entryability/EntryAbility.ets) |
| `harmony/entry/src/main/ets/music/` | [`Artwork.ets`](../harmony/entry/src/main/ets/music/Artwork.ets) · [`AudioOutput.ets`](../harmony/entry/src/main/ets/music/AudioOutput.ets) · [`Collections.ets`](../harmony/entry/src/main/ets/music/Collections.ets) · [`Lines.ets`](../harmony/entry/src/main/ets/music/Lines.ets) · [`MediaKeys.ets`](../harmony/entry/src/main/ets/music/MediaKeys.ets) · [`Queue.ets`](../harmony/entry/src/main/ets/music/Queue.ets) · [`Session.ets`](../harmony/entry/src/main/ets/music/Session.ets) · [`TrackList.ets`](../harmony/entry/src/main/ets/music/TrackList.ets) · [`Tracks.ets`](../harmony/entry/src/main/ets/music/Tracks.ets) |
| `harmony/entry/src/main/ets/pages/` | [`Index.ets`](../harmony/entry/src/main/ets/pages/Index.ets) · [`License.ets`](../harmony/entry/src/main/ets/pages/License.ets) · [`Player.ets`](../harmony/entry/src/main/ets/pages/Player.ets) · [`Plugins.ets`](../harmony/entry/src/main/ets/pages/Plugins.ets) · [`Settings.ets`](../harmony/entry/src/main/ets/pages/Settings.ets) |
| `harmony/entry/src/main/ets/plugins/` | [`Card.ets`](../harmony/entry/src/main/ets/plugins/Card.ets) · [`Catalog.ets`](../harmony/entry/src/main/ets/plugins/Catalog.ets) |
| `locales/` | [`actions.tsv`](../locales/actions.tsv) · [`appearance.tsv`](../locales/appearance.tsv) · [`core.tsv`](../locales/core.tsv) · [`equalizer.tsv`](../locales/equalizer.tsv) · [`errors.tsv`](../locales/errors.tsv) · [`index.tsv`](../locales/index.tsv) · [`installer.tsv`](../locales/installer.tsv) · [`languages.tsv`](../locales/languages.tsv) · [`launcher.tsv`](../locales/launcher.tsv) · [`lyrics.tsv`](../locales/lyrics.tsv) · [`music.tsv`](../locales/music.tsv) · [`plugins.tsv`](../locales/plugins.tsv) · [`settings.tsv`](../locales/settings.tsv) · [`shortcuts.tsv`](../locales/shortcuts.tsv) · [`statistics.tsv`](../locales/statistics.tsv) · [`storage.tsv`](../locales/storage.tsv) · [`tray.tsv`](../locales/tray.tsv) |
| `plugins/` | [`catalog.tsv`](../plugins/catalog.tsv) |
| `scripts/check/` | [`locales.mjs`](../scripts/check/locales.mjs) · [`plugins.mjs`](../scripts/check/plugins.mjs) · [`portable.ps1`](../scripts/check/portable.ps1) · [`smoke.ps1`](../scripts/check/smoke.ps1) |
| `scripts/` | [`dev.mjs`](../scripts/dev.mjs) · [`dev.ps1`](../scripts/dev.ps1) |
| `scripts/dev/` | [`actions.mjs`](../scripts/dev/actions.mjs) · [`desktop.cs`](../scripts/dev/desktop.cs) · [`desktop.ps1`](../scripts/dev/desktop.ps1) · [`direct.ps1`](../scripts/dev/direct.ps1) · [`linux.mjs`](../scripts/dev/linux.mjs) · [`menu.mjs`](../scripts/dev/menu.mjs) · [`run.mjs`](../scripts/dev/run.mjs) · [`silence.mjs`](../scripts/dev/silence.mjs) · [`test.mjs`](../scripts/dev/test.mjs) · [`windows.mjs`](../scripts/dev/windows.mjs) |
| `scripts/lib/` | [`apple-cross.ps1`](../scripts/lib/apple-cross.ps1) · [`build-tools.ps1`](../scripts/lib/build-tools.ps1) · [`build-uninstall.rs`](../scripts/lib/build-uninstall.rs) · [`catalog.mjs`](../scripts/lib/catalog.mjs) · [`embedded.mjs`](../scripts/lib/embedded.mjs) · [`fixture.mjs`](../scripts/lib/fixture.mjs) · [`harmony-source.ps1`](../scripts/lib/harmony-source.ps1) · [`mac-archive.mjs`](../scripts/lib/mac-archive.mjs) · [`mac-bundle.mjs`](../scripts/lib/mac-bundle.mjs) · [`mac-imports.json`](../scripts/lib/mac-imports.json) · [`mac-link.rs`](../scripts/lib/mac-link.rs) · [`mac-resources.mjs`](../scripts/lib/mac-resources.mjs) · [`mac-signature.mjs`](../scripts/lib/mac-signature.mjs) · [`mac-tools.psm1`](../scripts/lib/mac-tools.psm1) · [`mac-types.mjs`](../scripts/lib/mac-types.mjs) · [`release-flags.mjs`](../scripts/lib/release-flags.mjs) · [`release.ps1`](../scripts/lib/release.ps1) · [`reset-package.ps1`](../scripts/lib/reset-package.ps1) · [`uninstall.rs`](../scripts/lib/uninstall.rs) · [`windows-payload.mjs`](../scripts/lib/windows-payload.mjs) · [`windows-tools.ps1`](../scripts/lib/windows-tools.ps1) · [`windows-verify.mjs`](../scripts/lib/windows-verify.mjs) |
| `scripts/package/` | [`all.ps1`](../scripts/package/all.ps1) · [`artwork.mjs`](../scripts/package/artwork.mjs) · [`bundle-source.ps1`](../scripts/package/bundle-source.ps1) · [`linux.mjs`](../scripts/package/linux.mjs) · [`macos.ps1`](../scripts/package/macos.ps1) · [`notices.mjs`](../scripts/package/notices.mjs) · [`sign-linux.mjs`](../scripts/package/sign-linux.mjs) · [`verify-native.mjs`](../scripts/package/verify-native.mjs) · [`verify-release.ps1`](../scripts/package/verify-release.ps1) · [`windows.ps1`](../scripts/package/windows.ps1) |
| `scripts/signing/` | [`archive.ps1`](../scripts/signing/archive.ps1) · [`backup.ps1`](../scripts/signing/backup.ps1) · [`gpg.mjs`](../scripts/signing/gpg.mjs) · [`vault.ps1`](../scripts/signing/vault.ps1) |
| `src/audio/` | [`length.rs`](../src/audio/length.rs) · [`meter.rs`](../src/audio/meter.rs) · [`mod.rs`](../src/audio/mod.rs) · [`output.rs`](../src/audio/output.rs) · [`tests.rs`](../src/audio/tests.rs) · [`tone.rs`](../src/audio/tone.rs) |
| `src/audio/tone/` | [`tests.rs`](../src/audio/tone/tests.rs) |
| `src/domain/` | [`catalog.rs`](../src/domain/catalog.rs) · [`color.rs`](../src/domain/color.rs) · [`config.rs`](../src/domain/config.rs) · [`equalizer.rs`](../src/domain/equalizer.rs) · [`listening.rs`](../src/domain/listening.rs) · [`lyrics.rs`](../src/domain/lyrics.rs) · [`mod.rs`](../src/domain/mod.rs) · [`queue.rs`](../src/domain/queue.rs) · [`shortcuts.rs`](../src/domain/shortcuts.rs) · [`themes.rs`](../src/domain/themes.rs) · [`timestamp.rs`](../src/domain/timestamp.rs) · [`tones.rs`](../src/domain/tones.rs) · [`transfer.rs`](../src/domain/transfer.rs) |
| `src/domain/plugins/` | [`action.rs`](../src/domain/plugins/action.rs) · [`mod.rs`](../src/domain/plugins/mod.rs) · [`registry.rs`](../src/domain/plugins/registry.rs) · [`source.rs`](../src/domain/plugins/source.rs) · [`tests.rs`](../src/domain/plugins/tests.rs) |
| `src/i18n/` | [`build.rs`](../src/i18n/build.rs) · [`common.rs`](../src/i18n/common.rs) · [`launcher.rs`](../src/i18n/launcher.rs) · [`message.rs`](../src/i18n/message.rs) · [`mod.rs`](../src/i18n/mod.rs) |
| `src/` | [`incident.rs`](../src/incident.rs) · [`linux.rs`](../src/linux.rs) · [`main.rs`](../src/main.rs) · [`native_report.rs`](../src/native_report.rs) · [`packed.rs`](../src/packed.rs) |
| `src/installer/` | [`bootstrap.rs`](../src/installer/bootstrap.rs) · [`cleanup.rs`](../src/installer/cleanup.rs) · [`deploy.rs`](../src/installer/deploy.rs) · [`discovery.rs`](../src/installer/discovery.rs) · [`files.rs`](../src/installer/files.rs) · [`finish.ps1`](../src/installer/finish.ps1) · [`integration.rs`](../src/installer/integration.rs) · [`launch.rs`](../src/installer/launch.rs) · [`links.ps1`](../src/installer/links.ps1) · [`linux.rs`](../src/installer/linux.rs) · [`mac_bundle.rs`](../src/installer/mac_bundle.rs) · [`mac_desktop.rs`](../src/installer/mac_desktop.rs) · [`mac_entry.rs`](../src/installer/mac_entry.rs) · [`mac_install.rs`](../src/installer/mac_install.rs) · [`mac_launch.rs`](../src/installer/mac_launch.rs) · [`maintenance.rs`](../src/installer/maintenance.rs) · [`mod.rs`](../src/installer/mod.rs) · [`remove_task.ps1`](../src/installer/remove_task.ps1) · [`running.rs`](../src/installer/running.rs) · [`windows.rs`](../src/installer/windows.rs) · [`wizard.rs`](../src/installer/wizard.rs) |
| `src/installer/cleanup/` | [`tests.rs`](../src/installer/cleanup/tests.rs) |
| `src/installer/deploy/` | [`publish.rs`](../src/installer/deploy/publish.rs) · [`upgrade.rs`](../src/installer/deploy/upgrade.rs) |
| `src/installer/deploy/upgrade/` | [`switch.rs`](../src/installer/deploy/upgrade/switch.rs) · [`tests.rs`](../src/installer/deploy/upgrade/tests.rs) |
| `src/installer/discovery/` | [`macos.rs`](../src/installer/discovery/macos.rs) · [`tests.rs`](../src/installer/discovery/tests.rs) · [`windows.rs`](../src/installer/discovery/windows.rs) |
| `src/installer/mac_install/` | [`tests.rs`](../src/installer/mac_install/tests.rs) |
| `src/installer/running/` | [`macos.rs`](../src/installer/running/macos.rs) · [`windows.rs`](../src/installer/running/windows.rs) |
| `src/installer/wizard/` | [`installations.rs`](../src/installer/wizard/installations.rs) · [`language.rs`](../src/installer/wizard/language.rs) · [`paths.rs`](../src/installer/wizard/paths.rs) · [`removal.rs`](../src/installer/wizard/removal.rs) |
| `src/linux/` | [`desktop_entry.rs`](../src/linux/desktop_entry.rs) |
| `src/packed/` | [`pe.rs`](../src/packed/pe.rs) |
| `src/platform/` | [`login.ps1`](../src/platform/login.ps1) · [`login.rs`](../src/platform/login.rs) · [`mod.rs`](../src/platform/mod.rs) · [`notices.rs`](../src/platform/notices.rs) |
| `src/storage/` | [`database.rs`](../src/storage/database.rs) · [`desktop_icons.rs`](../src/storage/desktop_icons.rs) · [`diagnostics.rs`](../src/storage/diagnostics.rs) · [`files.rs`](../src/storage/files.rs) · [`library.rs`](../src/storage/library.rs) · [`location.rs`](../src/storage/location.rs) · [`mod.rs`](../src/storage/mod.rs) · [`operations.rs`](../src/storage/operations.rs) · [`profile.rs`](../src/storage/profile.rs) · [`tag_index.rs`](../src/storage/tag_index.rs) · [`writer.rs`](../src/storage/writer.rs) |
| `src/ui/` | [`actions.rs`](../src/ui/actions.rs) · [`artwork.rs`](../src/ui/artwork.rs) · [`browser.rs`](../src/ui/browser.rs) · [`capacity.rs`](../src/ui/capacity.rs) · [`decision.rs`](../src/ui/decision.rs) · [`failure.rs`](../src/ui/failure.rs) · [`flip.rs`](../src/ui/flip.rs) · [`font.rs`](../src/ui/font.rs) · [`library.rs`](../src/ui/library.rs) · [`lifecycle.rs`](../src/ui/lifecycle.rs) · [`media.rs`](../src/ui/media.rs) · [`message.rs`](../src/ui/message.rs) · [`mod.rs`](../src/ui/mod.rs) · [`motion.rs`](../src/ui/motion.rs) · [`native_keys.rs`](../src/ui/native_keys.rs) · [`path_field.rs`](../src/ui/path_field.rs) · [`picker.rs`](../src/ui/picker.rs) · [`player.rs`](../src/ui/player.rs) · [`popup.rs`](../src/ui/popup.rs) · [`qa.rs`](../src/ui/qa.rs) · [`regions.rs`](../src/ui/regions.rs) · [`reveal.rs`](../src/ui/reveal.rs) · [`settings.rs`](../src/ui/settings.rs) · [`shell.rs`](../src/ui/shell.rs) · [`shortcuts.rs`](../src/ui/shortcuts.rs) · [`style.rs`](../src/ui/style.rs) · [`swatch.rs`](../src/ui/swatch.rs) · [`transport.rs`](../src/ui/transport.rs) · [`tray.rs`](../src/ui/tray.rs) · [`widgets.rs`](../src/ui/widgets.rs) |
| `src/ui/actions/` | [`collection.rs`](../src/ui/actions/collection.rs) · [`files.rs`](../src/ui/actions/files.rs) · [`information.rs`](../src/ui/actions/information.rs) |
| `src/ui/actions/collection/` | [`tests.rs`](../src/ui/actions/collection/tests.rs) |
| `src/ui/appearance/` | [`library.rs`](../src/ui/appearance/library.rs) · [`mod.rs`](../src/ui/appearance/mod.rs) · [`palette.rs`](../src/ui/appearance/palette.rs) · [`picker.rs`](../src/ui/appearance/picker.rs) |
| `src/ui/browser/` | [`groups.rs`](../src/ui/browser/groups.rs) · [`navigation.rs`](../src/ui/browser/navigation.rs) · [`reorder.rs`](../src/ui/browser/reorder.rs) · [`statistics.rs`](../src/ui/browser/statistics.rs) · [`tests.rs`](../src/ui/browser/tests.rs) · [`toolbar.rs`](../src/ui/browser/toolbar.rs) |
| `src/ui/browser/statistics/` | [`charts.rs`](../src/ui/browser/statistics/charts.rs) · [`palette.rs`](../src/ui/browser/statistics/palette.rs) |
| `src/ui/library/` | [`collections.rs`](../src/ui/library/collections.rs) · [`index.rs`](../src/ui/library/index.rs) · [`sorting.rs`](../src/ui/library/sorting.rs) |
| `src/ui/media/linux/` | [`mod.rs`](../src/ui/media/linux/mod.rs) · [`player.rs`](../src/ui/media/linux/player.rs) · [`state.rs`](../src/ui/media/linux/state.rs) |
| `src/ui/media/` | [`macos.rs`](../src/ui/media/macos.rs) · [`windows.rs`](../src/ui/media/windows.rs) |
| `src/ui/picker/` | [`flow.rs`](../src/ui/picker/flow.rs) |
| `src/ui/player/` | [`bar.rs`](../src/ui/player/bar.rs) · [`desktop.rs`](../src/ui/player/desktop.rs) · [`lyric_style.rs`](../src/ui/player/lyric_style.rs) · [`lyrics.rs`](../src/ui/player/lyrics.rs) · [`time.rs`](../src/ui/player/time.rs) · [`verse.rs`](../src/ui/player/verse.rs) |
| `src/ui/player/bar/` | [`equalizer.rs`](../src/ui/player/bar/equalizer.rs) |
| `src/ui/player/bar/equalizer/` | [`plot.rs`](../src/ui/player/bar/equalizer/plot.rs) · [`profiles.rs`](../src/ui/player/bar/equalizer/profiles.rs) |
| `src/ui/player/desktop/` | [`controls.rs`](../src/ui/player/desktop/controls.rs) · [`native.rs`](../src/ui/player/desktop/native.rs) · [`paint.rs`](../src/ui/player/desktop/paint.rs) · [`turn.rs`](../src/ui/player/desktop/turn.rs) |
| `src/ui/player/desktop/native/` | [`linux.rs`](../src/ui/player/desktop/native/linux.rs) |
| `src/ui/popup/` | [`tests.rs`](../src/ui/popup/tests.rs) |
| `src/ui/qa/` | [`system.rs`](../src/ui/qa/system.rs) |
| `src/ui/reveal/` | [`samples.rs`](../src/ui/reveal/samples.rs) |
| `src/ui/settings/` | [`captions.rs`](../src/ui/settings/captions.rs) · [`navigation.rs`](../src/ui/settings/navigation.rs) · [`plugins.rs`](../src/ui/settings/plugins.rs) · [`storage.rs`](../src/ui/settings/storage.rs) · [`transfer.rs`](../src/ui/settings/transfer.rs) |
| `src/ui/settings/captions/` | [`palette.rs`](../src/ui/settings/captions/palette.rs) · [`tests.rs`](../src/ui/settings/captions/tests.rs) |
| `src/ui/settings/plugins/` | [`card.rs`](../src/ui/settings/plugins/card.rs) |
| `src/ui/style/` | [`caption.rs`](../src/ui/style/caption.rs) · [`number.rs`](../src/ui/style/number.rs) · [`resize.rs`](../src/ui/style/resize.rs) · [`segments.rs`](../src/ui/style/segments.rs) |
| `src/ui/swatch/` | [`fields.rs`](../src/ui/swatch/fields.rs) |
| `src/ui/tray/` | [`badge.rs`](../src/ui/tray/badge.rs) · [`flyout.rs`](../src/ui/tray/flyout.rs) · [`linux.rs`](../src/ui/tray/linux.rs) |
| `src/ui/tray/badge/` | [`macos.rs`](../src/ui/tray/badge/macos.rs) · [`windows.rs`](../src/ui/tray/badge/windows.rs) |
| `src/ui/tray/badge/windows/` | [`locations.rs`](../src/ui/tray/badge/windows/locations.rs) |

## 更新与校验

在项目根目录使用 Node.js，无需安装 npm 依赖。入口和职责维护在 [map.mjs](map.mjs) 中，生成的 `INDEX.md` 使用大写文件名。

```powershell
node sourcemap/map.mjs update
node sourcemap/map.mjs check
```

`update` 仅写入本页。`check` 只读，核对路径、文件名大小写、入口声明和生成结果。职责描述需随业务变化人工复核。

路径索引覆盖根构建文件、`src/` 中的 Rust 与 PowerShell、`locales/` 语言表及 `scripts/` 构建和检查工具。资源收集规则见 [release.ps1](../scripts/lib/release.ps1)。
