// A zero-filled PCM buffer exercises scanning, seeking and timed text without a recording.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

function chunk(id, bytes) {
    const out = Buffer.alloc(8 + bytes.length + bytes.length % 2)
    out.write(id, 0)
    out.writeUInt32LE(bytes.length, 4)
    bytes.copy(out, 8)
    return out
}

export function fixture(dir) {
    const folder = join(dir, 'silence')
    mkdirSync(folder)
    const format = Buffer.alloc(16)
    format.writeUInt16LE(1, 0)
    format.writeUInt16LE(1, 2)
    format.writeUInt32LE(8000, 4)
    format.writeUInt32LE(16000, 8)
    format.writeUInt16LE(2, 12)
    format.writeUInt16LE(16, 14)
    for (const [i, title] of ['June', 'River', 'Ocean'].entries()) {
        const tag = (id, value) => chunk(id, Buffer.from(value + '\0'))
        const info = Buffer.concat([Buffer.from('INFO'), tag('INAM', title),
            tag('IART', 'Sample ' + i), tag('IPRD', 'Album ' + i)])
        const bytes = chunk('RIFF', Buffer.concat([Buffer.from('WAVE'), chunk('fmt ', format),
            chunk('LIST', info), chunk('data', Buffer.alloc(150 * 16000))]))
        writeFileSync(join(folder, title + '.wav'), bytes)
        const rows = Array.from({ length: 12 }, (_, n) => '[00:' + String(n * 4).padStart(2, '0') + '.00]同步检查 ' + n)
        writeFileSync(join(folder, title + '.lrc'), rows.join('\n'))
    }
    return folder
}
