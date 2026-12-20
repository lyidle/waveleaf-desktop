// One catalog drives Info.plist, the signed resources and both ZIP verifiers.
import assert from 'node:assert/strict';
import { catalog, tags } from './catalog.mjs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const codes = tags.map(tag => tag === 'zh-CN' ? 'zh-Hans' : tag);
assert.equal(new Set(codes.map(code => code.toLowerCase())).size, codes.length, 'Duplicate .lproj directory');
export const localizationKeys = '<key>CFBundleDevelopmentRegion</key><string>' + codes[0] + '</string>\n'
    + '<key>CFBundleLocalizations</key><array>' + codes.map(code => '<string>' + code + '</string>').join('') + '</array>';

const launcher = catalog('launcher.tsv');
export const bundles = {
    app: { name: 'Waveleaf', exe: 'Waveleaf', id: 'dev.waveleaf.desktop', titles: launcher('听澜') },
    setup: { name: 'Waveleaf Setup', exe: 'Waveleaf', id: 'dev.waveleaf.setup', titles: launcher('听澜安装向导') },
    uninstall: { name: 'Uninstall', exe: 'Uninstall', id: 'dev.waveleaf.uninstall',
        titles: catalog('installer.tsv')('听澜卸载向导') },
};
const paths = codes.map(code => 'Resources/' + code + '.lproj/InfoPlist.strings');

export function localizedInfo(kind) {
    return paths.map((path, i) => {
        const name = bundles[kind].titles[i];
        const strings = { CFBundleName: name, CFBundleDisplayName: name };
        const text = Object.entries(strings).map(([key, value]) =>
            JSON.stringify(key) + ' = ' + JSON.stringify(value) + ';\n').join('');
        return [path, text];
    });
}

export function bundleResources(kind) {
    const payloads = kind === 'setup' ? ['Resources/Waveleaf.zip', 'Resources/Uninstall.zip'] : [];
    return ['Resources/Waveleaf.icns', ...paths, ...payloads];
}

export function bundleFiles(kind) {
    return ['Info.plist', 'MacOS/' + bundles[kind].exe, ...bundleResources(kind), '_CodeSignature/CodeResources'];
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    assert.equal(process.argv[2], '--files');
    console.log(JSON.stringify(Object.fromEntries(Object.keys(bundles).map(kind => [kind, bundleFiles(kind)]))));
}
