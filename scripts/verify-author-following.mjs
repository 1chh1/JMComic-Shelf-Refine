// Node 24, no WebView or user storage.
import assert from 'node:assert/strict'
import { ref, effectScope } from 'vue'
import { createAuthorFollowing } from '../src/shared/authorFollowing.ts'

const uid = ref()
const scope = effectScope()
const calls = []
const tick = () => new Promise(resolve => setImmediate(resolve))
const state = scope.run(() => createAuthorFollowing(() => uid.value, (owner, request) =>
  new Promise((resolve, reject) => calls.push({
    owner, request, reject,
    done: (...names) => resolve({ uid: owner, version: 1,
      authors: names.map((name, i) => ({ name, followedAt: 100 - i })) }),
  }))))
assert.equal(await state.setFollowing('A', true), false)
assert.equal(calls.length, 0)
uid.value = '1'
await tick()
calls[0].done('A B')
await tick()
assert.deepEqual(state.choices(['Ａ　B / 乙', '乙，丙']), [
  { name: 'A B', following: true }, { name: '乙', following: false },
  { name: '丙', following: false },
])
assert.equal(await state.setFollowing('甲／乙', true), false)
const add = state.setFollowing('乙', true)
const remove = state.setFollowing('乙', false)
await tick()
assert.equal(calls.length, 2)
assert.deepEqual(calls[1].request, { action: 'set', name: '乙', following: true })
calls[1].done('乙', 'A B')
assert.equal(await add, true)
await tick()
assert.equal(calls[2].request.following, false)
calls[2].reject('写入失败')
assert.equal(await remove, false)
assert.equal(state.error.value, '写入失败')
assert.equal(state.isFollowing('乙'), true)
const old = state.refresh()
const queued = state.setFollowing('丙', true)
await tick()
uid.value = '2'
assert.equal(state.authors.value.length, 0)
await tick()
uid.value = '1'
await tick()
assert.deepEqual(calls.map(c => c.owner), ['1','1','1','1','2','1'])
calls[5].done('新')
await tick()
calls[4].reject('旧错误')
calls[3].done('旧')
assert.deepEqual(await Promise.all([old, queued]), [false, false])
assert.equal(calls.length, 6)
assert.equal(state.error.value, '')
assert.equal(state.isFollowing('新'), true)
assert.equal(state.isFollowing('旧'), false)
assert.equal(state.busy.value, false)
uid.value = undefined
assert.equal(state.authors.value.length, 0)
assert.equal(state.ready.value, false)
scope.stop()
console.log('Author following offline checks passed')
