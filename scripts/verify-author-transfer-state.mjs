import { ref, effectScope } from 'vue'
import assert from 'node:assert/strict'
import { createAuthorTransfer } from '../src/shared/authorTransfer.ts'

const scope = effectScope()
const uid = ref()
const calls = []
let resolveFile
let refreshes = 0
const state = scope.run(() => createAuthorTransfer(() => uid.value, async (owner, request) => {
  calls.push({ owner, ...request })
  if (request.action === 'cancel') return null
  if (request.action === 'confirm') throw '预览已失效'
  return new Promise(resolve => { resolveFile = resolve })
}, async () => { refreshes++; return true }))
await state.start('export')
assert.equal(calls.length, 0)
uid.value = '1'
const delayed = state.start('replace')
uid.value = '2'
uid.value = '1'
resolveFile({ token: 'late', mode: 'replace' })
await delayed
assert.equal(state.preview.value, undefined)
assert.equal(calls.at(-1).action, 'cancel')
let job = state.start('merge')
resolveFile({ token: 'old', mode: 'merge' })
await job
uid.value = '2'
assert.deepEqual(calls.at(-1), { owner: '1', action: 'cancel', token: 'old' })
await state.confirm()
assert.equal(calls.length, 4)
job = state.start('export')
resolveFile(null)
await job
assert.equal(state.result.value, undefined)
assert.equal(state.error.value, '')
job = state.start('replace')
resolveFile({ token: 'stale', mode: 'replace' })
await job
await state.confirm()
assert.equal(state.warning.value, true)
await state.confirm()
assert.equal(state.error.value, '预览已失效')
assert.equal(refreshes, 0)
assert.equal(state.preview.value, undefined)
assert.equal(state.busy.value, false)
scope.stop()
console.log('PASS guest, A-B-A, invalidated preview, cancel and failed confirmation')
