// Exercises the actual reader modules in an isolated in-memory Web Storage harness.
const ts = require('typescript')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const vm = require('node:vm')
const storage = Object.create(null)
const reads = []
Object.defineProperties(storage, {
  getItem: { value(key) { reads.push(key); return storage[key] ?? null } },
  setItem: { value(key, value) { storage[key] = value } },
  removeItem: { value(key) { delete storage[key] } },
})
const handlers = []
const modules = new Map()
const window = { addEventListener: (type, fn) => { if (type === 'storage') handlers.push(fn) } }
function load(path) {
  if (path === 'vue') return require('vue')
  if (path === '../i18n.ts') return { t: key => key }
  if (modules.has(path)) return modules.get(path)
  const source = fs.readFileSync('src/reader/' + path, 'utf8').replaceAll('import.meta.hot', 'undefined')
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.CommonJS },
  })
  const exports = {}
  vm.runInNewContext(outputText, { require: load, exports, window, localStorage: storage })
  modules.set(path, exports)
  return exports
}
function update(key, value) {
  if (key === null) for (const k of Object.keys(storage)) delete storage[k]
  else if (value === null) delete storage[key]
  else storage[key] = JSON.stringify(value)
  reads.length = 0
  for (const fn of handlers) fn({ key, storageArea: storage })
  assert.deepEqual(reads, key === null ? ['view:localHistoryLimit'] : [key])
}

for (const prefix of ['reader:', 'reader-read:', 'novel:', 'reader-history:']) storage[prefix + 11] = '{broken'
storage['reader:12'] = JSON.stringify({ chapter: 2, totalChapters: 9 })
storage['reader:13'] = JSON.stringify({ chapter: 0, totalChapters: 1 })
storage['reader-read:12'] = JSON.stringify({ 2: 123, 4: { at: 250 } })
storage['novel:12'] = JSON.stringify({ chapter: 7 })
storage['reader-history:12'] = JSON.stringify({ comicId: 12, lastAt: 2, firstAt: 1 })
const comics = load('./progress.ts')
const novels = load('./novelProgress.ts')
const history = load('./history.ts')
assert.equal(comics.getProgress(12).chapter, 2)
assert.equal(comics.getProgress(13), undefined)
assert.equal(novels.getNovelProgress(12).chapter, 7)
assert.deepEqual([...comics.getReadChapters(12)], [2, 4])
assert.equal(history.listLocalHistory()[0].comicId, 12)
assert.equal(storage['reader:11'], '{broken')
console.log('PASS malformed records isolated, legacy data and single-chapter exclusion preserved')
update('reader:12', { chapter: 5, totalChapters: 9 })
assert.equal(comics.getProgress(12).chapter, 5)
assert.equal(novels.getNovelProgress(12).chapter, 7)
update('novel:12', null)
assert.equal(novels.getNovelProgress(12), undefined)
update('reader-history:12', null)
assert.equal(history.listLocalHistory().length, 0)
update('reader-read:12', null)
assert.equal(comics.isChapterRead(12, 4), false)
update(null)
assert.equal(comics.lastProgress(), undefined)
console.log('PASS one-key cross-window changes, deletion and clear')
history.setLocalHistoryLimit(1500)
for (let id = 1; id <= 1001; id++) storage['reader-history:' + id] = JSON.stringify({ comicId: id, firstAt: id, lastAt: id })
history.setLocalHistoryLimit(1000)
assert.equal(history.listLocalHistory().length, 1000)
assert.equal(storage['reader-history:1'], undefined)
history.recordLocalHistory({ comicId: 999, comicTitle: 'title', chapter: 2 })
assert.equal(history.listLocalHistory()[0].firstAt, 999)
assert.equal(history.listLocalHistory().length, 1000)
history.setLocalHistoryLimit(500)
assert.equal(history.listLocalHistory().length, 500)
assert.equal(history.listLocalHistory()[0].comicId, 999)
history.clearLocalHistory()
assert.equal(history.listLocalHistory().length, 0)
console.log('PASS history limits, deduplication, preservation of first read time and clearing')
