// Isolated muted profiles for scripts/check/portable.ps1 and dev smoke tests.
import { DatabaseSync } from 'node:sqlite'
import { existsSync, lstatSync, readFileSync, realpathSync } from 'node:fs'
import { relative, resolve, dirname, basename, isAbsolute, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
const [, , mode, file] = process.argv
const root = realpathSync(fileURLToPath(new URL('../..', import.meta.url)))
const rel = relative(root, realpathSync(dirname(file))).split(sep)
if (!isAbsolute(file) || basename(file) !== 'waveleaf.db'
  || !(rel[0] === 'target' && (rel[1] === 'qa' || /^run-[0-9a-f]{32}$/u.test(rel[1]))
    || mode === 'read' && rel.join('/') === 'local/preview/data')) {
  throw Error('Expected a test profile inside target or a read-only preview')
}
if (mode === 'create') {
  if (existsSync(file) || rel[0] !== 'target') throw Error('Expected a new target profile')
  const db = new DatabaseSync(file)
  try {
    db.exec(readFileSync(resolve(root, 'src/storage/schema.sql'), 'utf8'))
    db.exec("INSERT INTO preferences VALUES('volume','0'),('minimize_to_tray','false')")
  } finally { db.close() }
} else if (mode === 'read') {
  if (!lstatSync(file).isFile()) throw Error('Expected regular test database')
  const db = new DatabaseSync(file, { readOnly:true })
  try {
    db.exec('PRAGMA busy_timeout=2000; BEGIN;')
    const rows = q => db.prepare(q).all().map(r => r.path)
    console.log(JSON.stringify({
      roots:rows('SELECT path FROM roots ORDER BY position'),
      recent:rows('SELECT path FROM recent JOIN songs ON song=id ORDER BY position'),
      volume:Number(db.prepare("SELECT value FROM preferences WHERE key='volume'").get()?.value ?? 65),
      tracks:db.prepare('SELECT path FROM metadata JOIN songs ON song=id ORDER BY path').all(),
    }))
  } finally { db.close() }
} else throw Error('Expected create or read')
