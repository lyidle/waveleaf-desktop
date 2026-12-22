// Keep the task routes here. The directory index and declaration lines come from source.
import { lstatSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const command = process.argv[2] ?? 'check';
const output = 'sourcemap/INDEX.md';

// Each entry is a project-relative path, optionally followed by a unique function name.
const routes = [
    ['启动与配置', 'src/main.rs:start', 'src/main.rs:check_window', 'src/storage/mod.rs:data_dir', 'src/storage/mod.rs:open', 'src/ui/mod.rs:run'],
    ['异常报告与运行日志', 'src/incident.rs:init', 'src/native_report.rs', 'src/ui/failure.rs:interrupted', 'src/ui/message.rs:display', 'src/storage/diagnostics.rs:export'],
    ['局部与全局快捷键', 'src/domain/shortcuts.rs', 'src/ui/shortcuts.rs:shortcut', 'src/ui/native_keys.rs:replace', 'src/ui/native_keys.rs:reconcile'],
    ['弹出菜单与文件选择', 'src/ui/popup.rs:open', 'src/ui/picker.rs:pick', 'src/ui/popup/tests.rs', 'src/ui/picker/flow.rs'],
    ['窗口与键盘', 'src/ui/shell.rs:keyboard', 'src/ui/browser.rs:browser', 'src/ui/library.rs:locate'],
    ['添加目录与标签缓存', 'src/ui/library.rs:add_roots', 'src/storage/library.rs:run','src/storage/tag_index.rs:publish', 'src/ui/library.rs:accept_scan'],
    ['搜索、收藏与最近播放', 'src/ui/library.rs:filter', 'src/ui/library.rs:favorite', 'src/domain/config.rs:remember'],
    ['排序与首字母拖动', 'src/ui/browser/toolbar.rs:sort_menu', 'src/ui/library/sorting.rs:sort_tracks', 'src/ui/library/sorting.rs:sort_groups', 'src/ui/browser/navigation.rs:navigation', 'src/ui/library/index.rs:jump_to_section'],
    ['自定义拖动与换位动画', 'src/ui/flip.rs:offset', 'src/ui/browser/reorder.rs:hover_slot', 'src/ui/browser/reorder.rs:reorder_view', 'src/ui/browser/tests.rs:custom_drag_reverses_live_then_persists_in_each_scope'],
    ['艺术家、专辑与歌单', 'src/ui/library/collections.rs:rebuild_collections', 'src/ui/browser/groups.rs', 'src/domain/catalog.rs', 'src/ui/actions.rs:group_menu'],
    ['曲目信息与批量操作', 'src/ui/actions.rs:song_menu', 'src/ui/actions/information.rs:information', 'src/ui/actions/files.rs:complete_batch', 'src/storage/operations.rs:batch'],
    ['收听统计与排行榜', 'src/domain/listening.rs:add_at', 'src/ui/browser/statistics.rs:stats', 'src/ui/browser/statistics/charts.rs', 'src/ui/browser/statistics/palette.rs:format_slots', 'src/ui/browser.rs:time_span', 'src/ui/transport.rs:listened'],
    ['音频可读性与缓存', 'src/storage/library.rs:five_playable_partial_files_are_not_decode_failures', 'src/audio/length.rs', 'src/audio/tests.rs:seek_matrix'],
    ['播放队列与切歌', 'src/ui/transport.rs:play_in_view', 'src/domain/queue.rs:advance', 'src/ui/transport.rs:on_audio'],
    ['解码、时长与输出', 'src/audio/mod.rs:run', 'src/audio/length.rs:available_ms', 'src/audio/output.rs:open'],
    ['播放进度与局部刷新', 'src/ui/regions.rs:refresh_position', 'src/ui/regions.rs:displayed_position', 'src/ui/player.rs:timeline'],
    ['系统媒体卡片与远程控制', 'src/ui/media.rs:install', 'src/ui/media/windows.rs', 'src/ui/media/macos.rs', 'src/ui/qa/system.rs:verify_controls'],
    ['歌词定位与时间输入', 'src/ui/player/verse.rs', 'src/ui/player/time.rs:parse_time', 'src/ui/player/desktop/controls.rs'],
    ['底栏、封面与歌词', 'src/ui/player.rs:player', 'src/ui/artwork.rs:artwork', 'src/ui/player/lyrics.rs:read'],
    ['底栏浮层与固定状态', 'src/ui/player/bar.rs:player_pointer', 'src/ui/player/bar.rs:flyout', 'src/ui/player/bar.rs:toggle_queue'],
    ['桌面歌词与排版预览', 'src/domain/lyrics.rs', 'src/ui/settings/captions.rs:desktop_settings', 'src/ui/player/desktop.rs:toggle_desktop', 'src/ui/player/desktop/native.rs', 'src/ui/player/desktop/paint.rs:caption'],
    ['均衡器与输出绑定','src/domain/equalizer.rs:chain_for','src/audio/tone.rs:calculate','src/audio/tone.rs:attach','src/audio/tone/tests.rs','src/ui/player/bar/equalizer.rs:eq_body','src/ui/player/bar/equalizer/plot.rs','src/ui/player/bar/equalizer/profiles.rs','src/storage/profile.rs:save_equalizer'],
    ['音频设备与重连', 'src/audio/output.rs:devices', 'src/audio/output.rs:resume', 'src/audio/meter.rs:current', 'src/audio/mod.rs:failed_seek'],
    ['歌曲编号、添加时间与收听统计','src/storage/database.rs:write','src/storage/profile.rs:load','src/storage/profile.rs:move_paths','src/storage/profile.rs:counts','src/storage/profile.rs:moves_remap_order_favorites_and_statistics_in_one_commit'],
    ['空间管理与缓存释放','src/ui/settings/storage.rs:space_panel','src/ui/settings/storage.rs:manage_storage','src/storage/database.rs:measure','src/storage/database.rs:clear_metadata'],
    ['设置保存与高频操作', 'src/storage/mod.rs:save_playback', 'src/storage/writer.rs:enqueue', 'src/storage/writer.rs:sync'],
    ['设备与登录项', 'src/ui/settings.rs:choose_output', 'src/ui/settings.rs:choose_login', 'src/platform/login.rs'],
    ['保存与更改数据目录', 'src/storage/files.rs:save_file', 'src/storage/location.rs:relocate', 'src/storage/location.rs:resolve'],
    ['外观与配色交换', 'src/ui/appearance/mod.rs:appearance', 'src/ui/appearance/picker.rs', 'src/domain/themes.rs:import'],
    ['主题与扩散动画', 'src/domain/tones.rs:palette', 'src/ui/swatch.rs:open', 'src/ui/reveal.rs:begin_reveal', 'src/ui/reveal/samples.rs:rapid_switch', 'src/ui/motion.rs'],
    ['配置导入与导出', 'src/domain/transfer.rs:prepare', 'src/ui/settings/transfer.rs:apply_payload', 'src/ui/shortcuts.rs:replace_config'],
    ['内嵌字体与字形还原', 'src/ui/font.rs:expand', 'src/ui/font/glyphs.rs:restore', 'src/packed.rs', 'scripts/lib/font-pack.mjs', 'scripts/package/font.mjs'],
    ['语言、图标与许可', 'build.rs:main', 'src/i18n/build.rs:generate', 'src/platform/notices.rs:export'],
    ['安装启动器', 'src/installer/bootstrap.rs:unpack', 'src/installer/mac_entry.rs:install', 'src/installer/wizard.rs:show'],
    ['主题色图标、开始菜单和任务栏固定项', 'src/ui/tray/badge.rs:sync', 'src/ui/tray/badge/windows/locations.rs:roots', 'src/ui/tray/badge/windows.rs:refresh', 'src/storage/desktop_icons.rs:store', 'src/storage/desktop_icons.rs:release', 'src/ui/tray/badge/macos.rs:refresh'],
    ['系统托盘与首次关闭', 'src/ui/lifecycle.rs:install', 'src/ui/lifecycle.rs:close_requested', 'src/ui/tray.rs:hide', 'src/ui/tray.rs:show', 'src/ui/tray/flyout.rs:install'],
    ['可编辑路径与安装结果', 'src/ui/path_field.rs', 'src/installer/wizard/paths.rs:editor', 'src/installer/wizard/paths.rs:folder'],
    ['识别已有安装和目录冲突', 'src/installer/wizard/installations.rs:check_destination', 'src/installer/discovery.rs:scan', 'src/installer/discovery/windows.rs:registered', 'src/installer/discovery/macos.rs:registered'],
    ['原位升级与版本保护', 'src/installer/wizard/installations.rs:upgrade_candidate', 'src/installer/discovery.rs:verified_scan', 'src/installer/maintenance.rs:upgrade', 'src/installer/deploy/upgrade.rs:upgrade_with', 'src/installer/deploy/upgrade/switch.rs:switch', 'src/installer/windows.rs:prepare_upgrade'],
    ['运行中确认与退出', 'src/installer/wizard/removal.rs:await_exit', 'src/installer/running.rs', 'src/installer/running/windows.rs:force_close', 'src/installer/running/macos.rs:force_close'],
    ['卸载入口与清理归属', 'scripts/lib/uninstall.rs', 'src/installer/mac_launch.rs:uninstall', 'src/installer/cleanup.rs:prepare', 'src/installer/remove_task.ps1'],
    ['桌面快捷方式与归属', 'src/installer/mac_desktop.rs:prepare', 'src/installer/mac_desktop.rs:remove'],
    ['安装与卸载', 'src/installer/deploy.rs:install', 'src/installer/integration.rs:apply', 'src/installer/deploy.rs:uninstall'],
    ['保留数据后原位重装', 'src/installer/cleanup.rs:retained', 'src/installer/deploy/publish.rs:install', 'src/installer/deploy/publish.rs:a_late_collision_restores_the_staged_files_and_never_touches_user_data'],
    ['开发与原生界面验收', 'scripts/dev.ps1', 'scripts/check/smoke.ps1', 'src/ui/qa.rs:screens', 'scripts/check/portable.ps1'],
    ['打包与复验', 'scripts/package/all.ps1', 'scripts/lib/reset-package.ps1', 'scripts/package/bundle-source.ps1', 'scripts/package/verify-release.ps1'],
    ['源码选取与清单', 'scripts/lib/release.ps1:Get-WaveleafSourceFiles', 'scripts/lib/release.ps1:Test-WaveleafReleaseHashes'],
];

const tests = [
    ['关闭选择与菜单图标','src/ui/mod.rs:closing_asks_once_and_cancel_keeps_the_decision_open', 'src/ui/tray.rs:tray_and_menu_have_bundled_images', 'src/ui/tray/flyout.rs:tray_panel_is_independent_and_dismisses_on_escape_or_selection'],
    ['两组快捷键清空与恢复', 'src/ui/mod.rs:clear_shortcuts_requires_confirmation_and_restores_both_scopes', 'src/ui/native_keys.rs:bulk_clear_releases_every_key_and_reset_recovers_available_ones'],
    ['默认快捷方式与安装回滚', 'src/installer/mod.rs:new_install_defaults_to_desktop_and_windows_start_menu', 'src/installer/mac_desktop.rs:only_the_recorded_link_to_this_installation_is_owned', 'src/installer/mac_desktop.rs:install_rolls_back_and_never_overwrites_a_replacement'],
    ['路径草稿与完成页只读', 'src/installer/wizard/paths.rs:setup_paths_keep_drafts_and_finish_readonly'],
    ['升级、配置保留与回滚', 'src/installer/wizard/installations.rs:only_a_single_older_copy_offers_upgrade_and_cancel_keeps_it', 'src/installer/maintenance.rs:only_an_older_verified_install_can_be_upgraded', 'src/installer/deploy/upgrade/tests.rs:upgrades_both_executables_and_preserves_existing_choices', 'src/installer/deploy/upgrade/tests.rs:commit_error_restores_every_original_file'],
    ['已有安装和运行保护', 'src/installer/discovery/tests.rs:default_registered_and_typed_paths_use_the_same_files', 'src/installer/wizard/removal.rs:removal_delays_force_and_preserves_choices_on_cancel', 'src/installer/running/windows.rs:closing_requires_the_confirmed_live_registration'],
    ['选择清理与保护音频', 'src/installer/cleanup/tests.rs:default_keeps_profiles_and_opt_in_deletes_only_validated_app_files', 'src/installer/mac_install/tests.rs:finder_requests_only_the_installed_players_confirmation_wizard'],
    ['缩放、拖动与定位', 'src/ui/browser/tests.rs:library_navigation'],
    ['长列表正序与倒序', 'src/ui/library/index.rs:long_library_jumps_to_first_visible_row_in_either_direction'],
    ['曲库热扫与索引复用', 'src/storage/library.rs:warm_scan_keeps_the_5000_track_index_untouched'],
    ['曲库排序与统计时段', 'src/ui/library/sorting.rs:album_detail_and_custom_order_are_isolated_per_collection', 'src/domain/listening.rs:periods_follow_local_calendar_boundaries_and_moves', 'src/ui/browser/statistics/charts.rs:duration_omits_zero_components_and_keeps_months_distinct_from_minutes', 'src/ui/browser/statistics/palette.rs:series_and_bars_stay_visible_on_every_preset'],
    ['歌词浏览、归位与时间校验', 'src/ui/transport.rs:wheel_browses_then_recenters_and_time_entry_validates_without_losing_focus'],
    ['进度更新与歌词换行', 'src/ui/transport.rs:position_refreshes_only_the_timeline_and_changed_lyrics'],
    ['共享封面与重新扫描', 'src/ui/artwork.rs:directory_cover_is_shared_and_rescan_picks_up_replacement_and_removal', 'src/ui/library.rs:rescan_rebuilds_sections_once_and_reloads_sidecar_for_unchanged_audio'],
    ['字体逐字节还原', 'src/ui/font.rs:original_regular_face_unchanged'],
    ['队列与随机播放', 'src/domain/queue.rs:shuffle_is_reversible_and_keeps_current'],
    ['歌词与时间偏移', 'src/ui/player/lyrics.rs:repeated_timestamps_offset_and_translation'],
    ['断线时跳转', 'src/audio/tests.rs:failed_seek_keeps_position_and_cannot_play_without_an_output'],
    ['同名输出设备', 'src/audio/output.rs:duplicate_adapters_keep_the_chosen_label_or_leave_it_unavailable'],
    ['高频更新与关窗保存', 'src/storage/writer.rs:blocked_write_keeps_only_the_latest_pending_playback'],
    ['换设备与暂停', 'src/audio/tests.rs:switch_output_preserves_track_pause_and_gain'],
    ['更换数据目录', 'src/storage/location.rs:move_data_keeps_source_and_only_switches_on_success'],
    ['登录项归属', 'src/platform/login.rs:login_options_are_local_to_one_install'],
];

const files = new Set(['Cargo.toml', 'Cargo.lock', 'build.rs']);
const ignored = new Set(['target', 'dist', 'local', 'node_modules', 'data', 'private', 'cache', 'logs', 'out', 'sandbox', 'dev-data', 'credentials', 'secrets', 'connections']);
function scan(dir, allowed) {
    for (const item of readdirSync(join(root, dir), { withFileTypes: true })) {
        const name = item.name;
        if (name.startsWith('.') || ignored.has(posix.parse(name).name.toLowerCase())) continue;
        const path = dir + '/' + name;
        if (item.isSymbolicLink()) throw Error('索引范围内有重定向，请核对 ' + dir);
        if (item.isDirectory()) {
            if (/^[a-z0-9_-]+$/.test(name)) scan(path, allowed);
        } else if (item.isFile() && allowed.test(name)) {
            files.add(path);
        }
    }
}

function declaredAt(file, symbol) {
    const declaration = file.endsWith('.rs')
        ? /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:(?:async|unsafe|const)\s+)*fn\s+(\w+)\b/
        : /^\s*function\s+([\w-]+)\b/;
    const lines = readFileSync(join(root, file), 'utf8').split('\n');
    const hits = [];
    for (const [i, line] of lines.entries()) {
        if (declaration.exec(line)?.[1] === symbol) hits.push(i + 1);
    }
    if (hits.length !== 1) throw Error(file + ' 中入口 ' + symbol + ' 匹配 ' + hits.length + ' 处，请核对 map.mjs');
    return hits[0];
}

function link(entry, label) {
    const [file, symbol] = entry.split(':');
    if (!files.has(file)) throw Error('请核对路径与大小写 ' + file);
    const anchor = symbol ? '#L' + declaredAt(file, symbol) : '';
    const module = file.replace(/^src\//, '').replace(/\/mod\.rs$|\.rs$/, '');
    const name = label ?? (symbol ? module + '::' + symbol : file);
    return '[`' + name + '`](../' + file + anchor + ')';
}

function render() {
    const lines = [
        '# 听澜 · 源码地图',
        '',
        '[项目首页](../README.md) · [协作规则](../AGENTS.md) · [构建与验证](../docs/build.md) · [地图维护](#更新与校验)',
        '',
        '## 功能入口',
        '',
        '按任务查找相关入口。带函数名的链接直接指向声明行，完整相对路径见[路径索引](#路径索引)。',
        '',
        '| 职责 | 入口与相关实现 |',
        '| --- | --- |',
    ];
    for (const [role, ...entries] of routes) {
        lines.push('| ' + role + ' | ' + entries.map(entry => link(entry)).join(' · ') + ' |');
    }
    lines.push('', '## 回归测试', '', '| 场景 | 测试函数 |', '| --- | --- |');
    for (const [role, entry] of tests) lines.push('| ' + role + ' | ' + link(entry, entry.split(':')[1]) + ' |');

    const groups = new Map();
    for (const file of [...files].sort()) {
        const dir = posix.dirname(file);
        if (!groups.has(dir)) groups.set(dir, []);
        groups.get(dir).push(link(file, posix.basename(file)));
    }
    lines.push('', '## 路径索引', '', '| 目录 | 文件 |', '| --- | --- |');
    for (const [dir, entries] of groups) {
        lines.push('| `' + dir + '/` | ' + entries.join(' · ') + ' |');
    }
    lines.push('', '## 更新与校验', '',
        '在项目根目录使用 Node.js，无需安装 npm 依赖。入口和职责维护在 [map.mjs](map.mjs) 中，生成的 `INDEX.md` 使用大写文件名。',
        '', '```powershell', 'node sourcemap/map.mjs update', 'node sourcemap/map.mjs check', '```', '',
        '`update` 仅写入本页。`check` 只读，核对路径、文件名大小写、入口声明和生成结果。职责描述需随业务变化人工复核。',
        '', '路径索引覆盖根构建文件、`src/` 中的 Rust 与 PowerShell、`locales/` 语言表及 `scripts/` 构建和检查工具。资源收集规则见 [release.ps1](../scripts/lib/release.ps1)。', '');
    return lines.join('\n');
}

function main() {
    if (!['check', 'update'].includes(command) || process.argv.length > 3) {
        throw Error('用法 node sourcemap/map.mjs update | check');
    }
    const top = readdirSync(root);
    for (const path of [...files, 'src', 'locales', 'scripts', 'sourcemap']) {
        if (!top.includes(path) || lstatSync(join(root, path)).isSymbolicLink()) throw Error('请核对路径 ' + path);
    }
    const mapFiles = readdirSync(join(root, 'sourcemap'));
    const previous = mapFiles.includes('INDEX.md');
    if (!mapFiles.includes('map.mjs')) throw Error('请核对 sourcemap/map.mjs 的大小写');
    if (mapFiles.some(name => name !== 'INDEX.md' && name.toLowerCase() === 'index.md') ||
        (previous && !lstatSync(join(root, output)).isFile())) {
        throw Error('地图入口必须是普通文件 sourcemap/INDEX.md，注意大小写');
    }
    scan('src', /^[a-z0-9_]+\.(?:rs|ps1)$/);
    scan('locales', /^[a-z_]+\.tsv$/);
    scan('scripts', /^(?:[a-z0-9_-]+\.(?:mjs|ps1|psm1|rs)|mac-imports\.json)$/);
    const generated = render();
    const current = previous ? readFileSync(join(root, output), 'utf8').replaceAll('\r\n', '\n') : '';
    if (generated !== current) {
        if (command === 'check') throw Error('源码地图有变化，请运行 node sourcemap/map.mjs update');
        writeFileSync(join(root, output), generated);
    }
    console.log(output, command, '通过，功能入口', routes.length, '组，测试', tests.length, '项，索引', files.size, '个文件');
}

try {
    main();
} catch (error) {
    console.error(error.message);
    process.exitCode = 1;
}
