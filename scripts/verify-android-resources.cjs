// Extend the offline harness with simulated IPC, Tauri progress events and restart.
exports.install = () => {
  window.isTauri = true
  window.JMGallery.saveImage = (bytes, mime, name) => {
    window.album = { bytes: bytes.length, mime, name }
    return 'ok'
  }
  window.addEventListener('DOMContentLoaded', () => {
    const s = document.createElement('style')
    s.textContent = '.n-message{pointer-events:none!important}'
    document.head.append(s)
  })
  localStorage.setItem('view:readerLongPressSave', '1')
  const bridge = window.__TAURI_INTERNALS__,
    base = bridge.invoke
  const handlers = [],
    events = {}
  bridge.transformCallback = (fn) => handlers.push(fn) - 1
  const comic = {
    id: 42,
    name: '离线样本',
    author: ['海风'],
    comicDownloadDir: '/fixture',
    chapterInfos: [
      { chapterId: 10, chapterTitle: '缺失章节' },
      { chapterId: 11, chapterTitle: '海边', isDownloaded: true },
      { chapterId: 12, chapterTitle: '未下载' },
    ],
  }
  const saved = (key) => JSON.parse(localStorage.getItem(key) || '[]')
  const save = (key, rows) => localStorage.setItem(key, JSON.stringify(rows))
  let task = saved('queue')[0]
  if (task) task.state = 'Paused'
  window.finishSecond = () => {
    task = { comic, chapterInfo: comic.chapterInfos[1], downloadedImgCount: 3, totalImgCount: 3 }
    window.progress('Completed', 'TaskCreate')
  }
  window.progress = (state, event = 'TaskUpdate') => {
    task.state = state
    save('queue', event === 'TaskDelete' ? [] : [task])
    events['download-event']({ payload: { event, data: { ...task, chapterId: task.chapterInfo.chapterId } } })
  }
  bridge.invoke = async (cmd, a) => {
    if (cmd === 'plugin:event|listen') {
      events[a.event] = handlers[a.handler]
      return a.handler
    }
    if (cmd === 'get_comic') return { ...(await base(cmd, a)), chapterInfos: comic.chapterInfos }
    if (cmd === 'open_comic_reader') {
      calls.push([cmd, a])
      return {
        title: comic.name,
        chapters: comic.chapterInfos.map((c, i) => ({
          token: i + 1,
          chapterId: c.chapterId,
          title: c.chapterTitle,
          online: i !== 1,
          pageCount: i === 1 ? 3 : 0,
        })),
      }
    }
    if (cmd === 'sync_download_tasks' && task) {
      progress(task.state, 'TaskCreate')
      return
    }
    if (cmd === 'pause_download_task' || cmd === 'resume_download_task' || cmd === 'delete_download_task') {
      calls.push([cmd, a])
      if (cmd === 'delete_download_task') {
        progress('Paused', 'TaskDelete')
        task = null
      } else progress(cmd === 'pause_download_task' ? 'Paused' : 'Downloading')
      return
    }
    if (cmd === 'mobile_resources') {
      calls.push([cmd, a])
      const { kind, ids } = a.action
      if (kind === 'queue') {
        task = {
          comic: a.action.comic,
          chapterInfo: a.action.comic.chapterInfos.find((c) => c.chapterId === ids[0]),
          downloadedImgCount: 1,
          totalImgCount: 3,
        }
        progress('Pending', 'TaskCreate')
        return ids.length
      }
      if (kind === 'failures') return { 10: '模拟网络中断' }
      if (kind === 'list')
        return {
          rows: window.deleted
            ? []
            : [
                {
                  comic,
                  bytes: 95001,
                  parts: [
                    { id: 10, managed: true, ready: false },
                    { id: 11, managed: true, ready: true },
                  ],
                },
              ],
          skipped: 0,
        }
      if (kind === 'delete') window.deleted = true
      return true
    }
    if (cmd === 'local_shelf') {
      calls.push([cmd, a])
      const { kind, book, ids, page, id } = a.action
      if (kind === 'add') save('tmp', [book, ...saved('tmp').filter((x) => x.id !== book.id)])
      if (kind === 'books') return saved('tmp')
      if (kind === 'remove')
        save(
          'tmp',
          saved('tmp').filter((x) => !ids.includes(x.id)),
        )
      if (kind === 'collect') save('photos', [{ ...page, id: 'image', ext: 'jpg' }])
      if (kind === 'gallery') return saved('photos')
      if (kind === 'deleteImage')
        save(
          'photos',
          saved('photos').filter((x) => x.id !== id),
        )
      return true
    }
    return base(cmd, a)
  }
}
exports.run = async ({ p, assert, wait, click, back, shot }) => {
  const taskPage = () => p.locator('button[aria-label="下载任务"]').first().click()
  await click('连载')
  await p.locator('.comic-card').first().click()
  await wait('button.read')
  await p.locator('.quick-save').click()
  await p.locator('.actions button').filter({ hasText: '下载' }).click()
  await wait('.chapter-row')
  assert.equal(await p.locator('.chapter-row.disabled').count(), 1)
  await p.locator('.chapter-row').last().click()
  await p.locator('.choose-confirm').click()
  await p.locator('.sheet-option').first().click()
  await p.waitForFunction(() => localStorage.queue)
  assert.deepEqual(
    await p.evaluate(() => calls.find(([c, a]) => c === 'mobile_resources' && a.action.kind === 'queue')[1].action.ids),
    [10],
  )
  await back()
  await taskPage()
  await click('暂停')
  await click('继续')
  await p.evaluate(() => progress('Failed'))
  await p.getByText('模拟网络中断').waitFor()
  await click('重试')
  await back()
  await back()
  await click('我的')
  await wait('.about')
  await p.locator('.profile-box button').click()
  for (const username of ['demo', 'second']) {
    if (username === 'second') await click('＋ 添加账号')
    await p.locator('.n-dialog input').first().fill(username)
    await p.locator('.n-dialog input[type=password]').fill('offline-only')
    await p.locator('.n-dialog input[type=password]').press('Enter')
    await p
      .locator('.profile-box b')
      .filter({ hasText: username === 'second' ? '第二账号' : '模拟账号' })
      .waitFor()
    await p.waitForTimeout(400)
  }
  await click('切换')
  await p.locator('.profile-box b').filter({ hasText: '模拟账号' }).waitFor()
  await taskPage()
  await wait('.task')
  assert.equal(await p.locator('.task').count(), 1)
  assert(!(await p.evaluate(() => /offline-only|password|cookie|session/i.test(localStorage.queue))))
  assert.equal(await p.evaluate(() => JSON.parse(localStorage.tmp).length), 1)
  await p.reload()
  await wait('.feature')
  await p.waitForFunction(() => performance.now() > 220)
  await taskPage()
  await click('继续')
  await click('取消任务')
  await p.locator('.n-dialog').getByText('删除', { exact: true }).click()
  assert.equal(await p.evaluate(() => calls.find(([cmd]) => cmd === 'delete_download_task')[1].deleteFiles), false)
  await p.evaluate(() => finishSecond())
  await click('清除记录')
  await p.locator('.n-dialog:visible').last().getByText('删除', { exact: true }).click()
  await p.waitForFunction(() => calls.filter(([cmd]) => cmd === 'delete_download_task').length === 2)
  assert(
    !(await p.evaluate(
      () => window.deleted || calls.some(([cmd, a]) => cmd === 'delete_download_task' && a.deleteFiles),
    )),
  )
  await click('本地漫画')
  await wait('.library article')
  await p.locator('.library input').fill('海风')
  await click('章节与管理')
  await shot('a83-local')
  assert.equal(await p.locator('.parts button:disabled').count(), 2)
  await p.evaluate(() => (window.offlineStart = calls.length))
  await click('继续阅读')
  await wait('.reader-scroll.scroll img')
  await p.locator('.reader-scroll.scroll img').first().dispatchEvent('error')
  await p
    .getByText(/缺失或损坏/)
    .first()
    .waitFor()
  await p.locator('.reader-tools button').nth(1).click()
  await wait('.reader-scroll.paged img')
  await p.locator('.rail-btn').nth(1).click()
  await p.locator('.sheet-item').last().click()
  await p
    .locator('.reader-scroll')
    .evaluate((el) => el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: 120, clientY: 300 })))
  await click('保存原图到应用内画廊')
  await p.waitForFunction(() => localStorage.photos)
  await back()
  const offline = await p.evaluate(() => calls.slice(offlineStart).map(([cmd]) => cmd))
  assert(offline.includes('open_comic_reader'))
  assert(!offline.some((cmd) => ['get_comic', 'prepare_reader_chapter', 'open_reader_by_id', 'login'].includes(cmd)))
  assert.equal(await p.evaluate(() => JSON.parse(localStorage['reader:42']).chapter), 1)
  assert.equal(await p.evaluate(() => JSON.parse(localStorage['reader-history:42']).chapter), 1)
  assert.equal(await p.evaluate(() => JSON.parse(localStorage['mobile:page:42']).id), 11)
  await click('删除本地漫画')
  await back()
  await wait('.library article')
  await click('删除本地漫画')
  await click('确认操作')
  await p.waitForFunction(() => window.deleted)
  await click('画廊')
  await p.locator('.grid button').first().click()
  await click('1×')
  await click('存相册')
  await p.waitForFunction(() => window.album?.bytes > 0)
  await wait('.viewer img')
  await click('删除')
  await click('确认操作')
  await p.waitForFunction(() => localStorage.photos === '[]')
  await p.evaluate(
    () =>
      (localStorage.tmp = JSON.stringify([
        ...JSON.parse(localStorage.tmp),
        { id: 1001, name: '备用 A', author: '测试' },
        { id: 1002, name: '备用 B', author: '测试' },
      ])),
  )
  await back()
  await click('书架')
  await click('临时收藏')
  await wait('.library article')
  await p.locator('.library input[type=search]').fill('小林')
  await p.locator('.library article .body').first().click()
  await wait('button.read')
  await back()
  await click('移除')
  await click('确认操作')
  await p.waitForFunction(() => JSON.parse(localStorage.tmp).length === 2)
  await p.locator('.library input[type=search]').fill('')
  await p.locator('.library input[type=checkbox]').first().check()
  await p.locator('.library input[type=checkbox]').last().check()
  await click('移除所选 (2)')
  await click('确认操作')
  await p.waitForFunction(() => localStorage.tmp === '[]')
  assert(!(await p.evaluate(() => calls.some(([c, a]) => c === 'mobile_accounts' && a.action.kind === 'favorite'))))
  console.log(
    'PASS simulated selection, pause/resume, failure/retry, restart, account switches, cancel, clear completed, offline, page mode, history, gallery, temporary books and deletion isolation',
  )
}
