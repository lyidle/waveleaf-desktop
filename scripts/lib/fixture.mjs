// Isolated muted profiles for scripts/check/portable.ps1 and dev smoke tests.
import { DatabaseSync } from 'node:sqlite'
import { existsSync, lstatSync, readFileSync, realpathSync } from 'node:fs'
import { relative, resolve, dirname, basename, isAbsolute, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import { execFileSync } from 'node:child_process'

// Generate only when creating a profile. There is no copy of the settings schema here.
function preferences() {
  const test = 'storage::profile::tests::native_profile_fixture'
  const output = execFileSync('cargo', ['test', '--locked', '--quiet', '--bin', 'waveleaf', test, '--', '--exact', '--nocapture'], {
    cwd: root, windowsHide: true, encoding: 'utf8', stdio: ['ignore','pipe','inherit'],
    env: { ...process.env, WAVELEAF_PRINT_TEST_PREFS: '1' }
  })
  const line = output.split(/\r?\n/).find(row => row.startsWith('TEST_PREFS='))
  if (!line) throw Error('Missing native profile fixture')
  return JSON.parse(line.slice('TEST_PREFS='.length))
}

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
  const rows = preferences()
  const db = new DatabaseSync(file)
  try {
    db.exec(readFileSync(resolve(root, 'src/storage/schema.sql'), 'utf8'))
    const put = db.prepare('INSERT INTO preferences VALUES(?,?)')
    for (const [key,value] of rows) put.run(key,value)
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
      lyricsLocked:JSON.parse(db.prepare("SELECT value FROM preferences WHERE key='desktop'").get().value).locked,
      volume:Number(db.prepare("SELECT value FROM preferences WHERE key='volume'").get().value),
      tracks:db.prepare('SELECT path FROM metadata JOIN songs ON song=id ORDER BY path').all(),
    }))
  } finally { db.close() }
} else throw Error('Expected create or read')
