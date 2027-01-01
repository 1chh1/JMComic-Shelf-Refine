// Shared offline test for the two settings surfaces. No real file dialogs.
const assert = require('node:assert/strict')
exports.install = p => p.evaluate(() => {
  const api = window.__TAURI_INTERNALS__, original = api.invoke
  window.transfers = []
  api.invoke = async (cmd, args) => {
    if (cmd === 'author_following') return { version: 1, uid: args.uid, authors: [] }
    if (cmd !== 'author_transfer') return original(cmd, args)
    window.transfers.push(args)
    const { action, mode } = args.request
    if (action === 'cancel') return null
    if (action === 'export') return { total: 4 }
    if (action === 'preview') return { token: 'test', mode, count: 3, duplicates: 1, existing: 4,
      added: 1, overlap: 1, removed: mode === 'merge' ? 0 : 3, total: mode === 'merge' ? 5 : 2 }
    return { total: mode === 'merge' ? 5 : 2 }
  }
})
exports.run = async (p, uid) => {
  const pane = p.locator('.author-transfer').first()
  const click = name => pane.getByRole('button', { name, exact: true }).click()
  await pane.locator('summary').click()
  await click('导出关注作者列表')
  await pane.getByText('已导出 4 位作者。').waitFor()
  await click('导入关注作者列表')
  await pane.getByText(/文件内重复 1 条/).waitFor()
  await click('确认合并')
  await pane.getByText(/当前共关注 5 位/).waitFor()
  for (const cancel of [true, false]) {
    await click('清空本地关注作者列表并重新导入')
    await pane.getByText(/移除 3 位/).waitFor()
    await click('继续替换')
    await pane.getByText(/无法撤销/).waitFor()
    assert.equal(await p.evaluate(() => transfers.filter(a => a.request.action === 'confirm').length), 1)
    await click(cancel ? '取消' : '确认清空并重新导入')
  }
  await pane.getByText(/当前共关注 2 位/).waitFor()
  const calls = await p.evaluate(() => window.transfers)
  assert(calls.every(a => a.uid === uid))
  assert.deepEqual(calls.map(a => a.request.action), ['export','preview','confirm','preview','cancel','preview','confirm'])
  assert.equal(calls.at(-1).request.acknowledged, true)
  assert(await pane.evaluate(el => el.scrollWidth <= el.clientWidth + 1))
  console.log('PASS author transfers, counts, cancellation and replacement warning')
}
