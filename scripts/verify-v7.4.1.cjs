// Run after pnpm build with playwright-core available. No Tauri process, live account or external HTTP.
const { chromium } = require('playwright-core'),
  fs = require('fs'),
  path = require('path'),
  assert = require('node:assert/strict')
;(async () => {
  const browser = await chromium.launch({
    channel: 'msedge',
    headless: true,
    args: ['--disable-background-networking'],
  })
  try {
    for (const mode of [
      'soutu',
      'input-focus',
      'discovery',
      'ai-online',
      'vectors',
      'ai-local',
      'bulk-boundary',
      'folder-scope',
      'return-favorite',
      'reader-tools',
      'reader-prefetch',
      'resources',
      'drawer',
      'shell-guest',
      'shell',
      'single-menu-tools',
      'single-menu',
      'single-menu-grid',
      'single-cross',
      'notes',
      'notes-grid',
      'single',
      'single-grid',
      'cards',
      'auto-covers',
      'many-covers',
      'sync',
      'smart',
      'picked',
      'retry-cleanup',
      'normal',
      'stop',
      'unexpected',
    ]) {
      if (['--matrix','--palette','--effects'].some(arg=>process.argv.includes(arg)) && mode !== 'single-menu-grid') continue
      if ((process.argv.includes('--advanced') || process.argv.includes('--author-transfer') || process.argv.includes('--following')) && mode !== 'normal') continue
      if (process.env.QA_MODE && !process.env.QA_MODE.split(',').some(name => mode.includes(name))) continue
      const options = {
        serviceWorkers: 'block',
        deviceScaleFactor: mode === 'shell-guest' ? 1.5 : 1,
        viewport: { width: ['many-covers', 'single-cross', 'notes-grid'].includes(mode) ? 610 : 1000, height: 800 },
      }
      const p = process.argv.includes('--palette') ? await (await browser.newContext(options)).newPage() : await browser.newPage(options)
      p.setDefaultTimeout(3200)
      const errors = []
      p.on('pageerror', (e) => errors.push(e.message))
      const fixture = process.argv.includes('--palette') ? p.context() : p
      await fixture.route('**/*', (route) => {
        const u = new URL(route.request().url())
        if (u.hostname === 'comic.localhost')
          return route.fulfill({
            contentType: 'image/svg+xml',
            body: '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="800"><rect width="600" height="800" fill="orange"/></svg>',
          })
        if (u.hostname !== 'shelf.localhost') return route.abort()
        let file = path.join(process.cwd(), process.env.QA_DESKTOP_DIST || 'dist', u.pathname === '/' ? 'index.html' : u.pathname)
        return fs.existsSync(file) ? route.fulfill({ path: file }) : route.abort()
      })
      await fixture.addInitScript((mode) => {
        const label = location.search === '?reader' ? 'reader' : 'main'
        if (mode === 'shell') {
          localStorage.setItem('view:historySource', 'local')
          localStorage.setItem('view:comicLayout', 'grid')
        }
        if (mode === 'single-menu-grid') {
          localStorage.setItem('view:desktopDarkMode', '1')
          localStorage.setItem('view:favoriteGridColumns', '8')
        }
        if (mode.endsWith('-grid') && mode.startsWith('single')) localStorage.setItem('view:comicLayout', 'grid')
        if (!['notes-grid', 'cards', 'auto-covers', 'many-covers'].includes(mode))
          localStorage.setItem('shelf.overview.layout', 'table')
        const stored = new Set()
        const marks = { 1: { name: '甲', ids: [53, 54], removed: [], count: 1870 },
          2: { name: '乙', ids: [52, 54], removed: [], count: 1301 } }
        const mark = (uid, id, present) => {
          const row = marks[uid]
          row.ids = row.ids.filter(n => n !== id)
          row.removed = row.removed.filter(n => n !== id)
          ;(present ? row.ids : row.removed).push(id)
        }
        const singles = new Set()
        const example = (id) => ({
          id,
          author: '测试作者',
          name: '单本示例' + id,
          image: '',
          category: { title: '分类' },
          categorySub: { title: '子分类' },
          isDownloaded: false,
          isExported: false,
          comicDownloadDir: '',
          isFavorite: id === 51,
          tags: [],
        })
        const entry = (id, confirmed = true) => ({
          title: '条目' + id,
          author: '作者' + id,
          rank: id,
          folders: [33],
          confirmed,
        })
        const snapshot = (username, comics, limited = false) => ({
          username,
          comics,
          syncedAt: 1234567890000,
          limited,
          folders: { 33: '示例夹' },
        })
        const archive = {
          version: 1,
          accounts: {
            1: snapshot('甲', { 11: entry(11), 22: entry(22), 44: entry(44, false) }, true),
            2: snapshot('乙', { 11: entry(11), 33: entry(33), 44: entry(44) }),
          },
          tags: { 11: ['测试'], 33: ['示例'] },
        }
        const result = { version: 2, accounts: {}, comics: {} }
        for (const [uid, owner] of Object.entries(archive.accounts)) {
          const { comics, ...info } = owner
          result.accounts[uid] = { ...info, customTags: [] }
          for (const [id, { title, author, ...favorite }] of Object.entries(comics)) {
            let book = (result.comics[id] ??= {
              title,
              author,
              tags: archive.tags[id] ?? null,
              customTags: [],
              sources: {},
            })
            const customTags = id === '11' ? (uid === '1' ? ['标签1', '标签2'] : ['标签2', '标签3']) : ['其他']
            book.sources[uid] = { favorite, customTags }
            book.customTags = [...new Set([...book.customTags, ...customTags])]
          }
        }
        if (mode === 'many-covers' || mode === 'drawer') {
          for (let id = 100; id < 200; id++) result.comics[id] = { ...result.comics[11], title: '书目 ' + id }
        }
        const callbacks = new Map()
        const speedHandlers = []
        window.changeSpeed = speed => speedHandlers.forEach(f => f({ payload: { event: 'Speed', data: { speed } } }))
        let notifySync
        let syncRound = 0
        let counter = 0
        window.calls = []
        window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} }
        window.__TAURI_INTERNALS__ = {
          metadata: { currentWindow: { label }, currentWebview: { label } },
          transformCallback: (handler) => {
            callbacks.set(++counter, handler)
            return counter
          },
          unregisterCallback() {},
          convertFileSrc: () => '',
          invoke: async (cmd, args) => {
            window.calls.push([cmd, args])
            switch (cmd) {
              case 'get_reader_window_target': return null
              case 'author_following':
                if (args.request.action !== 'list') throw Error('unexpected author write')
                return { uid: args.uid, version: 1, authors: [] }
              case 'vector_index': {
                const j=args.job
                const db=window.vectorDb ??= {active:[],staged:[]}
                if(j.op==='status') return { ...db,count:db.active.length, compatible:!!db.active.length }
                if(j.op==='begin') return 'test-session'
                if(j.op==='put') db.staged.push(...j.keys)
                if(j.op==='commit') {db.active=j.keys;db.staged=[]}
                if(j.op==='delete') {db.active=[];db.staged=[]}
                if(j.op==='similar'||j.op==='query') return j.keys.filter(k=>k!==j.source).map((k,i)=>[k,0.9-i*0.05])
                return null
              }
              case 'ai_key':
                if (typeof args.key === 'string') window.hasAIKey = !!args.key
                return !!window.hasAIKey
              case 'search':
                if (args.keyword==='无结果 -純愛') return {SearchResult:{content:[],total:0}}
                if (args.keyword==='超时') throw 'offline'
                if (args.keyword==='直达') return {Comic:{...example(90),author:['示例'],is_favorite:false,description:'站内介绍'}}
                return {SearchResult:{content:[11,52,61,62,63,64,65].map(id=>({...example(id),
                  tags:id===64?['屏蔽']:[], isFavorite:id===65})),total:window.detailTags?160:7}}
              case 'ai_request': {
                const r = args.request
                if (window.aiFailure) throw 'http429'
                if ((mode==='discovery'||mode==='vectors') && r.system.includes('搜索规划器')) return {text:JSON.stringify({limit:r.input==='只要一本'?1:10,queries:[r.input==='仅本地成功'?'超时':'旅行']})}
                if (mode==='ai-online') {
                  if (r.system.includes('搜索规划器')) return {text:JSON.stringify({
                    queries:['旅行','旅','旅行','直达','超时','多余'],exclude:['示例63'],year:2021,sort:'Like'
                  }),tokens:20}
                  const results = JSON.parse(r.input).rows.map(row=>({ref:row.ref,reason:'推荐第'+row.ref+'本'}))
                  return {text:JSON.stringify({results:[...results,results[0],{ref:999}]}),tokens:42}
                }
                if(r.kind==='embedding'){
                  if(window.failEmbedding) throw 'http429'
                  await new Promise(resolve=>setTimeout(resolve,180))
                  return {vectors:JSON.parse(r.input).map(()=>Array(window.wrongDim?128:r.dimensions).fill(0.25)),tokens:12}
                }
                if (r.kind === 'models') return {models:['demo-chat']}
                if (r.input === 'Connection test') return {text:'OK',tokens:4}
                if (window.aiDelay) await new Promise(res=>setTimeout(res,650))
                return r.input.startsWith('{')
                  ? {text:JSON.stringify({results:[{ref:999,reason:'不存在'},{ref:1,reason:'匹配测试'},{ref:1}]}),tokens:45}
                  : {text:JSON.stringify({terms:['回溯'],exclude:[],authors:[],limit:r.input==='只要一本'?1:5}),tokens:21}
              }
              case 'get_bookmark_sources':
                return mode.startsWith('single-menu') || mode==='ai-online' ? structuredClone(marks) : {}
              case 'get_novel_list':
                return { total: 1, list: [{id: 101, name: '小说示例', author: '青川'}] }
              case 'get_novel_detail':
                return { id: 101, name: '小说示例', series: [{NCID: '901', title: '第一章'}] }
              case 'get_novel_chapter':
                return { content: '测试正文内容', title: '第一章' }
              case 'get_comic':
                if (args.aid === 52) await new Promise(r => setTimeout(r, 700))
                return { ...example(args.aid), tags: window.detailTags || [], author: ['测试作者'], chapterInfos: [], related_list: mode === 'drawer' && args.aid !== 777 ? [{id:'777', name:'相关示例'}] : [],
                  works: [], actors: [], series: [], description: '', is_favorite: marks[2].ids.includes(args.aid) }
              case 'get_favorites_index':
                return null
              case 'get_favorites_tags':
                return { tags: [], comics: [], cached: 0, total: 0 }
              case 'get_categories':
                return { categories: [], blocks: [] }
              case 'cross_favorite_options':
                return {
                  accounts: [
                    { uid: '1', name: '甲', available: true, count: args.refresh ? 1900 : 1899 },
                    { uid: '2', name: '乙', available: true, count: 2001 },
                    { uid: '3', name: '丙', available: false, count: null },
                  ],
                  owners: ['乙 (2)'], uncertain: [], hidden: false,
                }
              case 'cross_favorite_add':
                mark(args.accountUid, args.comicId, true)
                return { current: args.accountUid === '2', added: true, hidden: false, localFailed: false }
              case 'save_overview_note':
                result.notes ??= {}
                result.notes[args.comicId] = args.note
                return structuredClone(result)
              case 'sync_overview_comic': {
                const outcome = singles.has(args.comicId) ? 'already' : args.action === 'add' ? 'added' : 'imported'
                if (window.singleFailure) return window.singleFailure
                singles.add(args.comicId)
                result.changes ??= { 2: {} }
                result.changes['2'][args.comicId] ??= { at: Date.now(), present: true }
                result.comics[args.comicId] = {
                  title: '单本示例' + args.comicId,
                  author: '作者',
                  tags: [],
                  customTags: [],
                  sources: { 2: { favorite: { folders: [], rank: null, confirmed: true }, customTags: [] } },
                }
                stored.add(args.comicId)
                await new Promise((resolve) => setTimeout(resolve, 120))
                return { outcome, hidden: false, cover: true }
              }
              case 'get_comments':
                return { total: 1, list: [{ CID: '17', nickname: '读者', content: '桌面评论样本' }] }
              case 'get_ranking':
                if (mode === 'shell') return { total: 54, content: Array.from({ length: 54 }, (_, i) => example(90 + i)) }
                if (mode.startsWith('single-menu')) return { total: 4, content: [52, 53, 54, 55].map(example) }
                if (mode.startsWith('single') || mode.startsWith('reader-')) return { total: 1, content: [example(52)] }
                return { list: [], total: 0, content: [] }
              case 'get_serialization':
              case 'get_weekly':
                return { list: [], total: 0 }
              case 'get_weekly_info':
                return { categories: [{ id: '12', time: 'today' }], type: [{ id: '3', title: 'list' }] }
              case 'get_local_comics':
                return mode === 'resources' ? [101,102].map(id => ({...example(id), author:['作者'], chapterInfos:[]})) : []
              case 'local_shelf':
                if (args.action.kind === 'books') return mode === 'resources' ? [example(101),example(102)] : []
                if (args.action.kind === 'gallery' && mode === 'resources') return [
                  {id:'a',comicId:101,comicTitle:'画廊样例',chapterTitle:'第1话',chapterIndex:1,pageIndex:1,
                    owners:[],width:600,height:800,ext:'jpg',createdAt:1234567800000,cropOf:null}]
                return []
              case 'get_local_classification':
                if (mode === 'resources') return {tags:['短篇','长篇'],comics:[101,102].map((id,i) =>
                  ({id,title:'卷' + id,author:'示例作者',tags:[i ? '长篇' : '短篇']}))}
                return { tags: [], comics: [] }
              case 'overview_cover_index':
                return mode === 'resources' ? [101] : [...stored]
              case 'fetch_overview_covers':
                if (mode === 'many-covers') await new Promise((resolve) => setTimeout(resolve, 250))
                for (const id of args.ids) stored.add(id)
                return [...args.ids]
              case 'clear_favorites_overview':
                stored.clear()
                Object.assign(result, { accounts: {}, comics: {}, hidden: [], epoch: 'new' })
                return structuredClone(result)
              case 'set_overview_hidden': {
                result.hidden = args.hidden ? args.ids : []
                return structuredClone(result)
              }
              case 'overview_removal_profiles':
                return [
                  { uid: '1', name: '甲', available: true },
                  { uid: '2', name: '乙', available: true },
                ]
              case 'prepare_overview_removal': {
                const { scope } = args
                const retry = scope.kind === 'retry'
                const smart = scope.kind === 'duplicates' || mode === 'retry-cleanup'
                const chosen = scope.kind === 'selected' || scope.kind === 'current'
                window.task = retry || chosen || smart ? 1 : 2
                const targets = smart
                  ? ['甲 (1)']
                  : retry || scope.kind === 'current'
                    ? ['乙 (2)']
                    : chosen || smart
                      ? ['甲 (1)']
                      : ['甲 (1)', '乙 (2)']
                return {
                  token: retry ? 'retry' : smart ? 'clean' : chosen ? 'picked' : 'plan',
                  accounts: smart ? ['甲 (1)', '乙 (2)'] : targets,
                  ids: [11],
                  count: window.task,
                  smart,
                  merge: !!scope.merge || (smart && retry),
                  unavailable: [],
                  external: [],
                  skipped: smart ? [{ id: 44, title: '四十四', reason: 'uncertain' }] : [],
                  details: [
                    { id: 11, title: '条目11', keeper: smart ? '乙 (2)' : null, targets, last: !smart && !chosen },
                  ],
                }
              }
              case 'next_overview_removal': {
                const retry = args.token === 'retry'
                if (mode === 'retry-cleanup' && !retry) {
                  return {
                    name: '甲',
                    id: 11,
                    finished: true,
                    remaining: 0,
                    state: 'failed',
                    reason: '保留账号未确认收藏',
                    halt: false,
                  }
                }
                if (args.token === 'picked' || args.token === 'clean' || (mode === 'retry-cleanup' && retry)) {
                  delete result.comics[11].sources[1]
                  return { name: '甲', id: 11, finished: true, remaining: 0, state: 'removed', reason: '', halt: false }
                }
                await new Promise((r) => setTimeout(r, mode === 'stop' ? 900 : 100))
                const remaining = --window.task
                if (mode === 'unexpected')
                  return {
                    name: '甲',
                    id: 11,
                    remaining,
                    finished: false,
                    state: 'failed',
                    reason: 'Unexpected server response',
                    halt: true,
                  }
                if (retry) delete result.comics[11]
                else if (remaining === 1) delete result.comics[11].sources[1]
                return {
                  name: remaining ? '甲' : '乙',
                  id: 11,
                  remaining,
                  finished: !remaining,
                  state: retry ? 'absent' : remaining ? 'removed' : 'failed',
                  reason: remaining ? '' : '登录过期',
                  halt: false,
                }
              }
              case 'get_config':
                return {
                  language: mode === 'shell-guest' ? 'zh-TW' : 'zh-CN',
                  autoLogin: mode !== 'shell-guest',
                  blockedTags: mode === 'ai-online' ? ['屏蔽'] : [],
                  downloadDir: '',
                  exportDir: '',
                  username: '',
                  password: '',
                }
              case 'get_user_profile':
                if (window.failLogin) throw { message: 'offline' }
                return { uid: '2', username: '乙', photo: '' }
              case 'get_account_profiles':
                return { suggestedLogin: false, currentId: 'a', profiles: [{ id: 'a', username: '乙', running: true, count: 1730 }, { id: 'b', username: '甲', running: false, count: null }] }
              case 'get_sign_status':
                return { signed_today: true }
              case 'sync_favorites_overview': {
                syncRound++
                notifySync({
                  payload: { folder: 1, folders: 2, page: 13, pages: 25, segment: 2, segments: 3, attempt: 2 },
                })
                await new Promise((resolve) => setTimeout(resolve, 450))
                if (syncRound === 3) throw '首页漫画已变化，原档案未变'
                return {
                  ...structuredClone(result),
                  syncReport: {
                    read: 23,
                    retries: 1,
                    missing: syncRound === 2 ? 1 : 0,
                    limited: syncRound === 2,
                    duplicates: 0,
                    firstIssue: {
                      folder: 2,
                      page: 2,
                      firstCount: 20,
                      count: 3,
                      firstTotal: 23,
                      total: syncRound === 2 ? 25 : 23,
                      received: 3,
                    },
                  },
                }
              }
              case 'get_favorites_overview':
                if (mode==='ai-local'||mode==='vectors'||mode==='discovery') {
                  result.notes = {11:{alias:'我的别名',description:'回溯过去'},22:{alias:'秘密',description:'回溯'}}
                  result.hidden = window.hideSeed ? [11,22] : [22]
                }
              case 'transfer_favorites_overview_file':
                return structuredClone(result)
              case 'open_reader_by_id':
              case 'open_comic_reader':
                if (mode === 'reader-prefetch') return {title:'单本示例52', chapters:[123,124].map(token=>
                  ({token,title:'章节'+token,chapterId:token,online:false,pageCount:10}))}
                return { title:'单本示例52', chapters:[{ token:123, title:'章节', chapterId:111, online:false, pageCount:2 }] }
              case 'reader_upscale_available': return true
              case 'upscale_reader_page': {
                if (mode !== 'reader-prefetch') throw 'mock unavailable'
                if (window.finishPage) throw Error('overlapping upscale jobs')
                await new Promise(resolve=>{window.finishPage=()=>{window.finishPage=null;resolve()}})
                const canvas=document.createElement('canvas')
                canvas.width=12;canvas.height=16
                const blob=await new Promise(resolve=>canvas.toBlob(resolve))
                return blob.arrayBuffer()
              }
              case 'get_all_favorite_comics':
                await new Promise(r=>setTimeout(r,800))
                return [example(51)]
              case 'get_favorite_folder':
                if (mode === 'bulk-boundary') {
                  const ids = Array.from({length:42},(_,i)=>100+i).filter(id=>!marks[2].removed.includes(id))
                  return {total:ids.length,count:20,list:ids.slice((args.page-1)*20,args.page*20).map(example),folderList:[]}
                }
                if (mode === 'folder-scope' && window.rejectFolder && !args.folderId) throw {code:'favorite-fetch',message:'offline'}
                if (mode === 'folder-scope') return {
                  total:1, count:20, list:[example(Number(args.folderId) === 7 ? 52 : 51)],
                  folderList:[{name:'分组七',FID:'7',UID:'2'}]
                }
                if (mode === 'return-favorite') {
                  const list = marks[2].ids.map(example)
                  return { total:list.length, count:20, list, folderList:[] }
                }
                if (mode.startsWith('single'))
                  return {
                    total: 1,
                    count: 20,
                    list: [example(51)],
                    folderList: [{ name: '单本测试夹', FID: '7', UID: '2' }],
                  }
                return { total: 0, count: 40, list: [], folder_list: [], comics: [], folderList: [] }
              case 'toggle_favorite':
                if (window.rejectToggle) throw { message: 'offline' }
                mark(args.accountUid, args.comicId, args.desired)
                return args.desired
              case 'get_notifications':
                return { list: [], total: 0 }
              case 'plugin:event|listen':
                if (args.event === 'download-event') speedHandlers.push(callbacks.get(args.handler))
                if (args.event === 'bookmark-sources-changed') {
                  const refresh = callbacks.get(args.handler)
                  window.externalMark = (uid, id, present) => { mark(uid, id, present); refresh({ payload: null }) }
                }
                if (args.event === 'overview-sync-progress') notifySync = callbacks.get(args.handler)
                return ++counter
              default:
                return []
            }
          },
        }
      }, mode)
      await p.goto('http://shelf.localhost/')
      await p.waitForTimeout(320)
      const click = async (name) => p.getByRole('button', { name, exact: true }).last().click()
      if (mode === 'shell-guest') {
        const header = p.locator('.shell-header')
        await p.setViewportSize({ width: 600, height: 720 })
        await p.waitForTimeout(240)
        assert.equal(await header.locator('h1').innerText(), '搜尋')
        assert(await header.locator('.login').isVisible())
        assert(await header.locator('[data-tool=accounts]').isVisible())
        assert(await header.evaluate(el => el.scrollWidth <= el.clientWidth))
        await p.locator('[aria-controls=desktop-navigation]').click()
        await p.locator('[data-nav=favorite]').click()
        assert.equal(await header.locator('h1').innerText(), '收藏夾')
        await header.locator('.login').click()
        await p.locator('.n-modal:visible').first().waitFor()
        await p.keyboard.press('Escape')
        await p.waitForTimeout(400)
        await p.setViewportSize({ width: 1366, height: 768 })
        await p.waitForTimeout(250)
        assert(await p.locator('.shell-rail').isVisible())
        assert.equal(await p.locator('.shell-rail .nav-link').count(), 18)
        await p.locator('[data-nav=following]').click()
        await p.getByText('請登入以查看目前帳號的關注清單').waitFor()
        await p.locator('[data-nav=following-works]').click()
        await p.locator('[data-page=following-works] .empty').waitFor()
        assert(!await p.evaluate(()=>calls.some(([k])=>['author_following','author_works'].includes(k))))
        assert.equal(await p.evaluate(() => calls.filter(([k]) => ['get_user_profile','login','sync_favorites_overview','get_bookmark_sources'].includes(k)).length), 0)
        assert.deepEqual(errors, [])
        console.log('PASS shell: Traditional Chinese, signed-out controls, 150% display density, no background sign-in')
        await p.close()
        continue
      }
      const nav = async (label) => {
        const button = p.locator('.shell-rail').getByRole('button', { name: label, exact: true })
        if (!(await button.isVisible())) await p.getByRole('button', { name: '功能导航' }).click()
        await button.click()
      }
      if (process.argv.includes('--advanced')) {
        await require('./verify-search-flow.cjs')(p,false)
        assert.deepEqual(errors,[])
        return
      }
      if (process.argv.includes('--following')) {
        await require('./verify-desktop-following.cjs')(p, nav)
        assert.deepEqual(errors, [])
        return
      }
      if (process.argv.includes('--author-transfer')) {
        const test = require('./verify-author-transfer.cjs')
        await test.install(p)
        await nav('设置')
        await p.locator('.utility-drawer nav').getByText('账号', { exact: true }).click()
        await test.run(p, '2')
        assert.deepEqual(errors, [])
        return
      }
      if (mode === 'soutu') {
        const callsOf=cmd=>p.evaluate(k=>calls.filter(([name])=>name===k).map(([,a])=>a),cmd)
        const field=p.locator('[data-page=search] .search-tools input').first()
        await field.fill('保留输入')
        await nav('以图搜源')
        await click('打开搜图窗口')
        await nav('以图搜源')
        assert.deepEqual(await callsOf('open_soutubot_window'),Array(2).fill({browser:false}))
        assert.equal(await field.inputValue(),'保留输入')
        await p.evaluate(()=>Object.defineProperty(navigator,'clipboard',{value:{
          readText:async()=>{if(window.noClipboard)throw Error('denied');return '(C105) [社团A (作者B)] 夏日 旅行 2 [中国翻訳] (DL版)'}
        }}))
        const form=p.locator('.source-form')
        const paste=()=>p.locator('[data-source=paste]').click()
        await paste()
        assert.equal(await form.locator('input').inputValue(),'夏日 旅行 2')
        await form.getByText(/作者B/).click()
        assert.equal(await form.locator('input').inputValue(),'作者B')
        await click('重新清洗')
        await click('仅回填')
        assert.equal(await field.inputValue(),'夏日 旅行 2')
        assert.equal((await callsOf('search')).length,0)
        await p.evaluate(()=>window.noClipboard=true)
        await click('多标签精确搜索')
        await paste()
        await form.locator('textarea').fill('[汉化组] 雨天 故事 (后篇) [無修正]')
        assert.equal(await form.locator('input').inputValue(),'雨天 故事 (后篇)')
        await click('立即搜索')
        assert.deepEqual((await callsOf('search')).map(a=>a.keyword),['雨天 故事 (后篇)'])
        await field.fill('普通 搜索')
        await field.press('Enter')
        await p.waitForFunction(()=>calls.filter(([cmd])=>cmd==='search').length>=3)
        assert.deepEqual((await callsOf('search')).slice(1,3).map(a=>a.keyword),['普通','搜索'])
        await nav('设置')
        const drawer=p.locator('.utility-drawer')
        await drawer.locator('nav button').filter({hasText:'界面'}).click()
        assert.equal(await drawer.locator('[aria-label="以图搜源使用客户端主题"]').count(),0)
        await click('用浏览器打开搜图 ↗')
        assert.equal((await callsOf('open_soutubot_window')).at(-1).browser,true)
        await p.keyboard.press('Escape')
        await drawer.waitFor({state:'hidden'})
        await nav('以图搜源')
        assert.deepEqual((await callsOf('open_soutubot_window')).at(-1),{browser:false})
        assert.equal((await callsOf('ai_request')).length,0)
        assert.deepEqual(errors,[])
        console.log('PASS SoutuBot launch, consent, clipboard, title extraction, fill, manual search, browser fallback and original site style')
        await p.close()
        continue
      }
      if (mode === 'input-focus') {
        await nav('设置')
        const drawer=p.locator('.utility-drawer')
        const testField = async (el, value) => {
          await el.click()
          assert(await el.evaluate(e => document.activeElement === e))
          await p.keyboard.press('Control+a')
          await p.keyboard.type(value)
          assert.equal(await el.inputValue(), value)
        }
        for (const name of ['AI 服务','向量索引']) {
          await drawer.locator('nav button').filter({hasText:name}).click()
          const inputs=drawer.locator('input:not([type=checkbox])')
          await inputs.first().waitFor()
          for (const [i,el] of (await inputs.all()).entries()) {
            await testField(el,i===0?'https://example.org/v1':i===1?'test-key':i===2?'test-model':'123')
          }
        }
        assert.deepEqual(errors,[])
        console.log('PASS all 12 AI and embedding fields receive pointer focus and keyboard input')
        await p.close()
        continue
      }
      if (mode === 'discovery') {
        const ai = p.locator('.ai-page')
        const requests = ()=>p.evaluate(()=>calls.filter(([key])=>key==='ai_request').map(([,a])=>a.request.input))
        await nav('AI 搜索')
        await click('配置 AI 服务')
        await p.locator('.ai-form .n-switch').click()
        await p.locator('.ai-form input[type=password]').fill('fake-key')
        await p.locator('[data-ai=save]').click()
        await p.getByText('设置已保存',{exact:true}).waitFor()
        await p.keyboard.press('Escape')
        await p.locator('.utility-drawer').waitFor({state:'hidden'})
        const run = async text=>{
          await ai.locator('textarea').fill(text)
          await ai.locator('[data-ai=search]').click()
          await ai.locator('.ai-result').first().waitFor()
        }
        await click('综合搜索')
        await ai.locator('.exclude input').uncheck()
        await run('找旅行故事')
        const results=ai.locator('.ai-result')
        assert.equal(await results.count(),2)
        assert.equal(await ai.getByText(/JM11 ·/).count(),1)
        assert.equal((await requests()).length,4)
        await ai.locator('.thread button').first().click()
        await run('类似第二本的')
        const q=await requests()
        assert(q[4].includes('找旅行故事') && q[4].includes('类似第二本的') && q[4].includes('单本示例52'))
        assert.equal(q[4],q[6])
        assert(!q.join('').includes('我的别名'))
        await ai.locator('.thread button').first().click()
        await run('仅本地成功')
        assert.equal(await results.count(),1)
        assert.equal((await requests())[8],'仅本地成功')
        await run('只要一本')
        assert.equal(await results.count(),1,'a combined search must honor the requested total')
        const beforeHide=await requests()
        await ai.locator('.thread button').first().click()
        await p.evaluate(()=>window.hideSeed=true)
        await ai.locator('textarea').fill('换个作者')
        await ai.locator('[data-ai=search]').click()
        await ai.getByText(/上轮作品已移除/).waitFor()
        assert.deepEqual(await requests(),beforeHide)
        await p.evaluate(()=>window.hideSeed=false)
        await run('重新查找')
        await ai.locator('.modes').getByText('个性化推荐').click()
        assert.equal(await ai.locator('.traits label').count(),5)
        await ai.locator('.traits label').filter({hasText:'作者11'}).locator('input').uncheck()
        await ai.locator('.exclude input').last().check()
        await run('')
        const prefs=(await requests()).at(-2)
        assert(prefs.includes('作者33') && !/作者11|作者22|标签1|我的别名|回溯过去/.test(prefs))
        const first=await results.first().innerText()
        await ai.locator('.thread').getByText('换一批').click()
        await results.first().waitFor()
        assert.notEqual(await results.first().innerText(),first)
        const last=await results.first().innerText()
        await p.evaluate(()=>window.aiFailure=true)
        await ai.locator('.thread').getByText('换一批').click()
        await ai.getByText(/保留上批结果/).waitFor()
        assert.equal(await results.first().innerText(),last)
        await p.evaluate(()=>window.aiFailure=false)
        assert(!await p.evaluate(()=>JSON.stringify(localStorage).includes('类似第二本的')))
        assert.deepEqual(errors,[])
        console.log('PASS combined dedup, follow-up, reset, partial response, preference filtering and batch rotation')
        await p.close()
        continue
      }
      if (mode === 'ai-online') {
        const ai=p.locator('.ai-page')
        const text='  想看关于旅行的漫画  '
        const submit=ai.locator('[data-ai=search]')
        const regular=p.locator('[data-page=search] .search-tools input').first()
        await regular.fill('普通搜索保留')
        await nav('AI 搜索')
        await click('配置 AI 服务')
        await p.locator('.ai-form .n-switch').click()
        await p.locator('.ai-form input[type=password]').fill('fake-key')
        await p.locator('[data-ai=save]').click()
        await p.getByText('设置已保存',{exact:true}).waitFor()
        await p.keyboard.press('Escape')
        await p.locator('.utility-drawer').waitFor({state:'hidden'})
        await click('在线搜索')
        await ai.locator('textarea').fill(text)
        await submit.click()
        const hits=ai.locator('.ai-result')
        await hits.first().waitFor()
        assert.equal(await hits.count(),3)
        const callsOf = key=>p.evaluate(k=>calls.filter(([cmd])=>cmd===k).map(([,a])=>a),key)
        const tasks=await callsOf('search')
        assert.equal(tasks.length,4)
        assert(tasks.every(a=>a.page===1 && a.year===2021 && a.sort==='Like'))
        const prompts=await callsOf('ai_request')
        assert.equal(prompts[0].request.input,text)
        const candidates=JSON.parse(prompts[1].request.input).rows
        assert.deepEqual(candidates.map(row=>row.title).sort(),['单本示例61','单本示例62','单本示例90'])
        assert(candidates.every(row=>!('custom' in row || 'alias' in row || 'owners' in row)))
        assert.equal((await callsOf('get_comic')).length,2)
        if(process.env.QA_SHOTS)await p.screenshot({path:process.env.QA_SHOTS+'/online.png'})
        for (const pos of [0,1]) {
          await hits.nth(pos).click()
          await p.locator('.detail-info').waitFor()
          await p.locator('[data-action=back]').click()
          assert.equal(await hits.count(),3)
        }
        await hits.first().click({button:'right'})
        await p.locator('.context-favorite:visible').waitFor()
        await p.keyboard.press('Escape')
        await p.waitForTimeout(220)
        await ai.locator('.result-foot button[title="收藏"]').first().click()
        await p.getByText('跨账号收藏',{exact:true}).last().click()
        await p.locator('.n-modal .profile-row').first().waitFor()
        await p.keyboard.press('Escape')
        await p.locator('.n-modal').waitFor({state:'hidden'})
        assert.equal(await hits.count(),3)
        await ai.locator('.history-toggle').click()
        await ai.locator('.examples button').first().click()
        await hits.first().waitFor()
        assert.equal((await callsOf('ai_request'))[2].request.input,text)
        for (let n=0;n<10;n++) {
          await ai.locator('textarea').fill('新提问'+n)
          await submit.click()
          await hits.first().waitFor()
        }
        await ai.locator('.history-toggle').click()
        assert.equal(await ai.locator('.examples button').count(),10)
        assert((await ai.locator('.examples button').first().innerText()).includes('新提问9'))
        assert(!await p.evaluate(()=>JSON.stringify(localStorage).includes('新提问')))
        await nav('搜索')
        assert.equal(await regular.inputValue(),'普通搜索保留')
        assert.equal((await callsOf('toggle_favorite')).length,0)
        assert.deepEqual(errors,[])
        console.log('PASS online query limits, filters, dedup, direct hit, ranking, detail return, right click, ten session questions and ordinary search isolation')
        await p.close()
        continue
      }
      if (mode === 'vectors') {
        const ai = p.locator('.ai-page')
        const pane = p.locator('.vector-settings')
        const requests = ()=>p.evaluate(()=>calls.filter(([cmd,a])=>cmd==='ai_request' && a.request.kind==='embedding').map(([,a])=>JSON.parse(a.request.input)))
        await nav('AI 搜索')
        await click('配置 AI 服务')
        await p.locator('.ai-form .n-switch').click()
        await p.locator('.ai-form input[type=password]').fill('fake-chat')
        await p.locator('[data-ai=save]').click()
        await p.getByText('设置已保存',{exact:true}).waitFor()
        await p.locator('.settings-layout nav button').filter({hasText:'向量索引'}).click()
        await pane.locator('.n-switch').click()
        await pane.locator('input[type=password]').fill('fake-embed')
        await pane.locator('input[type=number]').nth(1).fill('1')
        await pane.locator('[data-vec=save]').click()
        await pane.getByText('设置已保存',{exact:true}).waitFor()
        await pane.locator('[data-vec=update]').click()
        await pane.getByText(/待发送 3 条/).waitFor()
        assert.equal((await requests()).length,0)
        if (process.env.QA_SHOTS) await p.screenshot({path:process.env.QA_SHOTS+'/vectors.png'})
        await pane.locator('[data-vec=start]').click()
        await pane.getByText('暂停',{exact:true}).click()
        await pane.getByText(/已暂停/).waitFor()
        await pane.locator('[data-vec=update]').click()
        await pane.locator('[data-vec=start]').click()
        await pane.getByText(/索引已更新/).waitFor()
        const texts = (await requests()).flat()
        assert.equal(texts.length,3)
        assert(!texts.some(s=>/我的别名|标签1|回溯|条目22|秘密/.test(s)))
        await pane.locator('[data-vec=update]').click()
        await pane.getByText(/待发送 0 条/).waitFor()
        // Simulate an index being replaced by another window between preview and confirmation.
        await p.evaluate(()=>{window.originalKeys=window.vectorDb.active; window.vectorDb.active=window.originalKeys.slice(1)})
        await pane.locator('[data-vec=update]').click()
        await pane.getByText(/待发送 1 条/).waitFor()
        await p.evaluate(()=>{window.vectorDb.active=window.originalKeys.slice(0,-1)})
        await pane.locator('[data-vec=start]').click()
        await pane.getByText(/收藏或索引已变化/).waitFor()
        assert.equal((await requests()).flat().length,3)
        await p.evaluate(()=>{window.vectorDb.active=window.originalKeys})
        await p.keyboard.press('Escape')
        await pane.waitFor({state:'hidden'})
        await ai.locator('textarea').fill('旅行')
        await ai.locator('[data-ai=search]').click()
        await ai.getByText('匹配测试').waitFor()
        assert.equal((await requests()).length,4)
        await ai.locator('.result-foot button').click()
        await p.locator('.similar-list button').first().waitFor()
        assert.equal(await p.locator('.similar-list button').count(),2)
        assert.equal((await requests()).length,4)
        await p.mouse.click(12,260)
        await p.keyboard.press('Escape')
        await p.waitForTimeout(350)
        assert(await p.locator('.similar-list').isVisible())
        await p.locator('.similar-list button').first().click()
        await p.locator('.detail-drawer .detail-info').waitFor()
        await p.locator('[data-action=back]').click()
        await p.locator('.similar-list button').last().waitFor()
        await p.locator('.similar-list button').last().click()
        await p.locator('.detail-drawer .detail-info').waitFor()
        await p.locator('[data-action=back]').click()
        await p.locator('.n-modal .n-card-header__close').click()
        await p.locator('.similar-list').waitFor({state:'hidden'})
        await p.evaluate(()=>window.failEmbedding=true)
        await ai.locator('[data-ai=search]').click()
        await ai.getByText(/本次已使用原有关键词检索/).waitFor()
        await ai.getByText('匹配测试').waitFor()
        await p.evaluate(()=>{window.failEmbedding=false;window.aiFailure=true})
        await ai.locator('.thread button').first().click()
        await ai.locator('textarea').fill('接着找')
        await ai.locator('[data-ai=search]').click()
        await ai.locator('[role=alert]').first().waitFor()
        assert.equal(await ai.locator('.thread button').first().innerText(),'改为独立提问','retry should retain follow-up context')
        await p.evaluate(()=>window.aiFailure=false)
        await ai.locator('[data-ai=search]').click()
        await ai.getByText('匹配测试').waitFor()
        assert.deepEqual((await requests()).at(-1),['旅行\n接着找'])
        const send=async text=>{
          await ai.locator('textarea').fill(text)
          await ai.locator('[data-ai=search]').click()
          await ai.locator('.ai-result').first().waitFor()
        }
        await ai.locator('.modes').getByText('综合搜索').click()
        await send('首轮')
        assert.equal(await ai.locator('.ai-result').count(),2)
        await ai.locator('.thread button').first().click()
        for(const q of ['第二轮','第三轮','第四轮','第五轮']) await send(q)
        assert.deepEqual((await requests()).at(-1),['第二轮\n第三轮\n第四轮\n第五轮'])
        assert.equal(await ai.locator('.thread .truncate').count(),3)
        const chats=await p.evaluate(()=>calls.filter(([c,a])=>c==='ai_request' && a.request.kind==='chat').map(([,a])=>a.request.input))
        assert(!chats.at(-2).includes('首轮') && chats.at(-2).includes('条目11') && !chats.at(-2).includes('我的别名'))
        assert.equal(chats.at(-4),chats.at(-2))
        for (const mode of ['在线搜索','个性化推荐']) {
          await ai.locator('.modes').getByText(mode).click()
          assert.equal(await ai.locator('.thread').count(),0)
          await send('按模式重新查询')
          await ai.locator('.thread button').first().click()
          await send('再推荐')
          assert.equal(await ai.locator('.thread .truncate').count(),2)
        }
        assert.equal((await requests()).length,12)
        await ai.locator('.modes').getByText('本地收藏').click()
        await p.evaluate(()=>window.vectorDb.active=[])
        await send('无向量时')
        await ai.getByText(/本次已使用原有关键词检索/).waitFor()
        await p.evaluate(()=>{window.vectorDb.active=window.originalKeys;window.wrongDim=true})
        await send('维度不匹配')
        await ai.getByText(/本次已使用原有关键词检索/).waitFor()
        await p.evaluate(()=>window.wrongDim=false)
        await nav('收藏总览')
        await p.locator('.similar-link:visible').first().click()
        await p.locator('.similar-list').waitFor()
        assert.equal((await requests()).length,13)
        assert.deepEqual(errors,[])
        console.log('PASS vectors: estimate, opt-in, private fields excluded, pause/resume, incremental reuse, hybrid, offline similar and fallback')
        await p.close()
        continue
      }
      if (mode === 'ai-local') {
        const ai = p.locator('.ai-page')
        const drawer = p.locator('.utility-drawer')
        const callsOf = name => p.evaluate(name=>calls.filter(([k])=>k===name).map(([,a])=>a),name)
        await nav('AI 搜索')
        await ai.getByText(/3 本已确认/).waitFor()
        assert.equal((await callsOf('ai_request')).length,0)
        await click('配置 AI 服务')
        await drawer.locator('.n-switch').click()
        await drawer.locator('input[type=password]').fill('mock-only-private')
        await click('获取模型')
        await drawer.getByText(/已读取 1 个模型/).waitFor()
        await click('测试连接')
        await drawer.getByText(/连接成功/).waitFor()
        await drawer.locator('[data-ai=save]').click()
        await drawer.getByText('设置已保存',{exact:true}).waitFor()
        assert(!await p.evaluate(()=>JSON.stringify(localStorage).includes('mock-only-private')))
        if (process.env.QA_SHOTS) await p.screenshot({path:process.env.QA_SHOTS+'/ai-settings.png'})
        await p.keyboard.press('Escape')
        await drawer.waitFor({state:'hidden'})
        await ai.locator('textarea').fill('寻找穿越故事')
        await ai.locator('[data-ai=search]').click()
        await ai.getByText('匹配测试').waitFor()
        assert.equal(await ai.locator('.ai-result').count(),1)
        const req = await callsOf('ai_request')
        assert.equal(req.length,4)
        const data = JSON.parse(req.at(-1).request.input)
        assert.equal(data.rows.length,1)
        assert.equal(data.rows[0].title,'条目11')
        assert.deepEqual(Object.keys(data.rows[0]).sort(),['author','ref','score','tags','title'])
        assert(!JSON.stringify(req).includes('mock-only-private'))
        if (process.env.QA_SHOTS) await p.screenshot({path:process.env.QA_SHOTS+'/ai-local.png'})
        await ai.locator('.ai-result').click()
        await p.locator('.detail-drawer .detail-info').waitFor()
        await p.locator('[data-action=back]').click()
        await ai.getByText('匹配测试').waitFor()
        await p.evaluate(()=>window.aiFailure=true)
        await ai.locator('textarea').fill('我的别名')
        await ai.locator('[data-ai=search]').click()
        await ai.getByText(/以下是本地关键词/).waitFor()
        assert.equal(await ai.locator('.ai-result').count(),1)
        await p.evaluate(()=>{window.aiFailure=false;window.aiDelay=true})
        await ai.locator('[data-ai=search]').click()
        await ai.getByText('取消',{exact:true}).click()
        await p.waitForTimeout(800)
        assert.equal(await ai.locator('.ai-result').count(),0)
        assert.equal((await callsOf('ai_cancel')).length,1)
        await p.evaluate(()=>window.aiDelay=false)
        await ai.getByText('AI 服务',{exact:true}).click()
        await drawer.locator('input[type=checkbox]').last().check()
        await drawer.locator('[data-ai=save]').click()
        await drawer.getByText('设置已保存',{exact:true}).waitFor()
        await p.keyboard.press('Escape')
        await drawer.waitFor({state:'hidden'})
        await ai.locator('.n-select').first().click()
        await p.getByText('甲 · 1',{exact:true}).last().click()
        await ai.getByText(/1 本已确认/).waitFor()
        await ai.locator('[data-ai=search]').click()
        await ai.getByText('匹配测试').waitFor()
        const opted = JSON.parse((await callsOf('ai_request')).at(-1).request.input).rows[0]
        assert.equal(opted.notes,'回溯过去')
        assert.equal(opted.alias,undefined)
        assert.equal(opted.custom,undefined)
        assert.equal(opted.owners,undefined)
        await ai.locator('.n-select').first().click()
        await p.getByText('乙 · 2',{exact:true}).last().click()
        await ai.getByText(/3 本已确认/).waitFor()
        assert.equal(await ai.locator('.thread,.ai-result').count(),0)
        await ai.locator('.modes').getByText('综合搜索').click()
        await p.evaluate(()=>window.aiDelay=true)
        const baseline=(await callsOf('ai_request')).length
        await ai.locator('textarea').fill('取消综合搜索')
        await ai.locator('[data-ai=search]').click()
        await ai.getByText('取消',{exact:true}).click()
        await ai.locator('.modes').getByText('在线搜索').click()
        await p.waitForTimeout(760)
        assert.equal((await callsOf('ai_request')).length,baseline+1)
        assert.equal(await ai.locator('.thread,.ai-result').count(),0)
        assert.equal(await ai.locator('textarea').inputValue(),'')
        for (const cmd of ['toggle_favorite','sync_favorites_overview','edit_local_classification','next_overview_removal']) {
          assert.equal((await callsOf(cmd)).length,0)
        }
        assert.deepEqual(errors,[])
        console.log('PASS AI: disabled default, mock vault, models, chat, local notes, privacy, hidden, invented IDs, dedup, detail, rate limit and cancellation')
        await p.close()
        continue
      }
      if (mode === 'bulk-boundary') {
        await nav('收藏夹')
        const fav = p.locator('[data-page=favorite]')
        const check = fav.locator('.favorite-card-select')
        await check.first().waitFor()
        assert.equal(await check.count(),40)
        await click('本页全选')
        assert.equal(await fav.locator('[aria-checked=true]').count(),40)
        await fav.locator('.n-pagination-item').filter({hasText:/^2$/}).first().click()
        await fav.getByText('单本示例140',{exact:true}).waitFor()
        assert.equal(await fav.locator('[aria-checked=true]').count(),0)
        await click('本页全选')
        await click('取消收藏（2 本）')
        await p.locator('.n-dialog__action button').first().click()
        await p.waitForTimeout(400)
        const writes = () => p.evaluate(()=>calls.filter(([k])=>k==='toggle_favorite').map(([,a])=>[a.comicId,a.accountUid,a.desired]))
        assert.deepEqual(await writes(),[])
        await click('取消收藏（2 本）')
        await p.locator('.n-dialog__action button').last().click()
        await fav.getByText('单本示例100',{exact:true}).waitFor()
        assert.deepEqual(await writes(),[[140,'2',false],[141,'2',false]])
        assert.equal(await check.count(),40)
        assert.deepEqual(errors,[])
        console.log('PASS bulk: 40 per page, flip clears, cancel never writes, only second page removed, last page fallback')
        await p.close()
        continue
      }
      if (mode === 'folder-scope') {
        await nav('收藏夹')
        await click('全部列出')
        const fav = p.locator('[data-page=favorite]')
        await fav.locator('.favorite-list-row').first().click()
        await fav.getByText('已选中 1 本',{exact:true}).waitFor()
        await fav.getByRole('button',{name:'全选',exact:true}).click()
        await fav.locator('.n-select').first().click()
        await p.getByText('分组七',{exact:true}).last().click()
        await fav.locator('.favorite-list-row').filter({hasText:'单本示例52'}).first().waitFor()
        await p.waitForTimeout(900)
        await fav.getByText('已选中 0 本',{exact:true}).waitFor()
        await p.evaluate(()=>window.rejectFolder=true)
        await fav.locator('.n-select').first().click()
        await p.getByText('全部',{exact:true}).last().click()
        await p.waitForTimeout(350)
        assert((await fav.locator('.n-select').first().innerText()).includes('分组七'))
        assert.equal(await fav.locator('.favorite-list-row').filter({hasText:'单本示例52'}).count(),1)
        assert.deepEqual(errors,[])
        console.log('PASS long-list selection cannot leak across folders')
        await p.close()
        continue
      }
      if (mode === 'return-favorite') {
        await nav('收藏夹')
        const fav = p.locator('[data-page=favorite]')
        const card = id => fav.locator('.comic-card').filter({hasText:'单本示例'+id})
        await card(54).hover()
        await card(54).locator('.favorite-card-select').click()
        await card(52).locator('img').click()
        const detail = p.locator('.detail-drawer')
        await detail.locator('button[title^="已收藏"]').click()
        await p.getByText('取消收藏', {exact:true}).last().click()
        await detail.locator('button[title="收藏"]').waitFor()
        await detail.locator('[data-action=back]').click()
        await card(52).waitFor({ state:'detached' })
        assert.equal(await card(54).locator('.favorite-card-select').getAttribute('aria-checked'), 'true')
        assert.deepEqual(await p.evaluate(()=>calls.filter(([k])=>k==='toggle_favorite').map(([,a])=>[a.comicId,a.desired])),[[52,false]])
        assert.deepEqual(errors, [])
        console.log('PASS removing in drawer updates source folder and retains unrelated selections')
        await p.close()
        continue
      }
      if (mode.startsWith('reader-')) {
        await nav('排行榜')
        await p.locator('img[data-cover-id]:visible').first().click()
        const detail = p.locator('.detail-drawer')
        await detail.getByRole('button',{name:'阅读', exact:true}).first().click()
        await p.locator('img.paged-image').waitFor()
        if(mode==='reader-prefetch'){
          await require('./verify-reader-prefetch.cjs')(p,assert)
          assert.deepEqual(errors,[])
          await p.close()
          continue
        }
        await p.getByRole('button',{name:'上下滑动',exact:true}).click()
        const image = p.locator('[data-zoom-page] img').first()
        await image.waitFor()
        const width = (await image.boundingBox()).width
        await image.dispatchEvent('wheel',{ctrlKey:true,deltaY:-120,bubbles:true,cancelable:true})
        await p.locator('.is-zoomed').waitFor()
        assert((await image.boundingBox()).width > width)
        const viewport = p.locator('.is-zoomed').first()
        const previousTop = await viewport.evaluate(el=>el.scrollTop)
        const box = await viewport.boundingBox()
        await p.mouse.move(box.x + box.width/2, box.y + box.height/2)
        await p.mouse.down()
        await p.mouse.move(box.x + box.width/2, box.y + box.height/2 - 85, {steps:5})
        await p.mouse.up()
        assert(await viewport.evaluate(el=>el.scrollTop) > previousTop)
        await p.getByRole('button',{name:'超分 ×2'}).click()
        await p.waitForFunction(()=>calls.some(([k,a])=>k==='upscale_reader_page' && a.token===123))
        await p.getByText(/当前页无法超分/).waitFor()
        await p.mouse.click(box.x + box.width/2, box.y + box.height/3, {button:'right'})
        await p.getByText('收藏第 1 页到画廊', {exact:true}).last().click()
        const saved = await p.evaluate(()=>calls.find(([k,a])=>k==='local_shelf' && a.action.kind==='collect')?.[1].action.page)
        assert.equal(saved.token,123)
        assert.equal(saved.pageIndex,0)
        assert.equal(saved.chapterId,111)
        await p.keyboard.press('Escape')
        await image.waitFor({state:'hidden'})
        assert(await detail.isVisible())
        assert.deepEqual(errors, [])
        console.log('PASS comic zoom, drag, upscale fallback, original page gallery dispatch, reader return')
        await p.close()
        continue
      }
      if (mode === 'resources') {
        const area = p.locator('.shell-page:visible')
        await nav('本地分类')
        await area.locator('.book').first().waitFor()
        await area.getByTitle('网格模式').click()
        await area.locator('.tiles img').first().waitFor()
        assert.equal(await area.locator('.initials').count(), 1)
        await area.locator('.chip').first().click()
        assert.equal(await area.locator('.book').count(), 1)
        await nav('临时收藏')
        await area.locator('.tick').first().click()
        await area.locator('.selection-bar').waitFor()
        await area.locator('input[placeholder]').fill('102')
        assert.equal(await area.locator('.book').count(),1)
        assert.equal(await area.locator('.selection-bar').count(),0)
        await nav('画廊')
        await area.locator('.photo').click()
        await p.locator('.viewer').waitFor()
        await p.keyboard.press('Escape')
        await p.locator('.viewer').waitFor({state:'hidden'})
        await nav('本地库存')
        await area.locator('.inventory-check').first().click()
        assert.equal(await area.locator('.local-inventory.selected').count(),1)
        await area.locator('input:not([readonly])[placeholder]').first().fill('102')
        assert.equal(await area.locator('.local-inventory').count(),1)
        assert.equal(await area.locator('.local-inventory.selected').count(),0)
        await nav('设置')
        const drawer = p.locator('.utility-drawer')
        await drawer.locator('nav button').filter({hasText:'界面'}).click()
        await drawer.locator('header button').first().click()
        await p.locator('.utility-drawer.expanded').waitFor()
        if (process.env.QA_SHOTS) await p.screenshot({path:process.env.QA_SHOTS + '/settings.png'})
        await p.keyboard.press('Escape')
        await drawer.waitFor({state:'hidden'})
        await p.locator('[data-tool=about]').click()
        await drawer.waitFor()
        await drawer.locator('header button').last().click()
        await drawer.waitFor({state:'hidden'})
        assert.deepEqual(errors, [])
        assert(!await p.evaluate(() => calls.some(([k,a]) => ['toggle_favorite','fetch_overview_covers','edit_local_classification'].includes(k) ||
          (k === 'local_shelf' && !['books','gallery'].includes(a.action.kind)))))
        console.log('PASS resources: local covers, fallback, tag filter, temporary selection, gallery, inventory, settings and about')
        await p.close()
        continue
      }
      if (mode === 'shell') {
        const size = async (width, height = 800) => {
          await p.setViewportSize({ width, height })
          await p.waitForTimeout(220)
          assert.equal(await p.evaluate(() => document.documentElement.scrollWidth > innerWidth), false)
        }
        const snap = async name => {
          await p.waitForTimeout(270)
          if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/' + name + '.png' })
        }
        const rail = p.locator('.shell-rail')
        const page = p.locator('.shell-page:visible')
        const tool = key => p.locator('[data-tool="' + key + '"]')
        const burger = p.locator('[aria-controls="desktop-navigation"]')
        assert.equal(await page.getAttribute('data-page'), 'search')
        const pages = await rail.locator('[data-nav]').evaluateAll(nodes => nodes.map(n => n.dataset.nav))
        assert.equal(pages.length, 13)
        assert.deepEqual(pages.slice(pages.indexOf('favorites-overview'),pages.indexOf('classification')+1),
          ['favorites-overview','following','following-works','classification'])
        assert.equal(await p.locator('[data-page^="following"]').count(), 0)
        assert.equal(await p.locator('[data-page="favorites-overview"]').count(), 0)
        assert.equal(await p.evaluate(() => calls.filter(([k]) => k === 'get_favorites_overview').length), 0)
        assert(await p.locator('.is-folded').count())
        await size(1440, 900)
        assert.equal(await p.locator('.is-folded').count(), 0)
        await nav('排行榜')
        await snap('shell-wide')
        await p.locator('.brand .shell-icon').click()
        assert(await p.locator('.is-folded').count())
        await p.reload()
        await p.waitForTimeout(450)
        assert(await p.locator('.is-folded').count())
        await p.locator('.brand button.brand-icon').click()
        await p.locator('[data-action="theme"]').click()
        assert(await p.locator('html[data-shelf-dark]').count())
        await nav('排行榜')
        await snap('shell-dark')
        const listing = page.locator('.grid').first()
        const pos = await listing.evaluate(e => { e.scrollTop = 360; return e.scrollTop })
        assert(pos > 100)
        await nav('每周连载')
        assert.equal(await page.getAttribute('data-page'), 'serial')
        await nav('排行榜')
        await p.waitForTimeout(180)
        assert.equal(await listing.evaluate(e => e.scrollTop), pos)
        const card = page.locator('img[data-cover-id]').nth(15)
        await card.click()
        await p.locator('[data-action=back]').click()
        assert.equal(await page.getAttribute('data-page'), 'weekly')
        await tool('tasks').click()
        await p.locator('.shell-tasks').waitFor()
        await page.locator('img[data-cover-id]').nth(16).click()
        await p.locator('.detail-drawer').waitFor()
        assert.equal(await page.getAttribute('data-page'), 'weekly')
        assert(!await p.locator('.shell-tasks').isVisible())
        await p.locator('[data-action=back]').click()
        await p.locator('.shell-tasks').waitFor()
        await p.keyboard.press('Escape')
        await p.locator('.shell-tasks').waitFor({state:'hidden'})
        for (const [name, id] of [['搜索','search'],['本地分类','classification'],['临时收藏','temporary'],['画廊','gallery'],
            ['小说','novel'],['本地库存','downloaded'],['收藏夹','favorite'],['收藏总览','favorites-overview']]) {
          await nav(name)
          assert.equal(await page.getAttribute('data-page'), id)
        }
        await p.waitForTimeout(320)
        const query = page.locator('input').first()
        await query.fill('条目22')
        await nav('小说')
        await nav('收藏总览')
        await p.waitForTimeout(300)
        assert.equal(await query.inputValue(), '条目22')
        await query.fill('')
        await tool('history').click()
        await p.locator('.hist-panel').waitFor()
        await p.keyboard.press('Escape')
        await p.locator('.hist-panel').waitFor({ state: 'hidden' })
        await tool('tasks').click()
        await p.locator('.shell-tasks').waitFor()
        assert(await rail.evaluate(el => el.scrollHeight <= el.clientHeight + 1))
        await p.locator('.transfer-bar').click()
        await p.evaluate(() => window.changeSpeed('3.25 MB/s'))
        assert((await p.locator('.transfer-bar').innerText()).includes('3.25 MB/s'))
        await p.locator('.transfer-bar').click()
        assert((await p.locator('.shell-tasks').innerText()).includes('3.25 MB/s'))
        await tool('tasks').click()
        await size(800, 720)
        assert(await p.locator('.is-folded').count())
        await size(600, 720)
        assert(!(await rail.isVisible()))
        await burger.click()
        assert(await rail.isVisible())
        await snap('shell-narrow-nav')
        assert(await rail.evaluate(el => el.scrollHeight <= el.clientHeight + 1))
        await p.keyboard.press('Escape')
        assert(!(await rail.isVisible()))
        await nav('排行榜')
        assert(!(await rail.isVisible()))
        await snap('shell-narrow')
        await nav('浏览历史')
        await p.locator('.hist-panel').waitFor()
        await p.keyboard.press('Escape')
        await nav('设置')
        await p.locator('.n-modal:visible').first().waitFor()
        await p.keyboard.press('Escape')
        await p.waitForTimeout(420)
        await tool('accounts').click()
        await p.locator('.account-panel.current').getByText('1730 / 2000').waitFor()
        await p.locator('.account-panel').getByText('— / 2000').waitFor()
        if (process.env.QA_SHOTS) await snap('accounts')
        await p.keyboard.press('Escape')
        await p.waitForTimeout(420)
        await size(1280)
        assert(await rail.isVisible())
        assert(!(await p.locator('.is-folded').count()))
        const log = await p.evaluate(() => calls.map(([k]) => k))
        assert.equal(log.filter(k => k === 'sync_download_tasks').length, 1)
        for (const cmd of ['toggle_favorite','sync_favorite_folder','sync_favorites_overview','cross_favorite_add','next_overview_removal'])
          assert(!log.includes(cmd), cmd)
        assert.deepEqual(errors, [])
        await p.close()
        console.log('PASS shell: responsive navigation, folding, dark mode, details/back, scroll, retained filters, history, settings, profiles and live background tasks')
        continue
      }
      await nav('收藏总览')
      await p.waitForTimeout(450)
      const rows = () => p.locator('tbody tr')
      const first = () => rows().filter({ hasText: '条目11' })
      const select = () => first().locator('.n-checkbox').first().click()
      const seen = async (cmd) => p.evaluate((k) => calls.filter(([c]) => c === k).length, cmd)
      const reset = async () =>
        p.evaluate(() => {
          window.calls = []
        })
      await reset()
      const modal = p.locator('.n-modal')
      const lastScope = () => p.evaluate(() => calls.filter(([k]) => k === 'prepare_overview_removal').at(-1)[1].scope)
      const lastIDs = () => p.evaluate(() => calls.filter(([k]) => k === 'prepare_overview_removal').at(-1)[1].ids)
      const acknowledge = () => modal.locator('.n-checkbox').last().click()
      if (mode === 'drawer') {
        const source = p.locator('[data-page=favorites-overview]')
        const drawer = p.locator('.detail-drawer')
        const query = source.locator('input').first()
        await query.fill('书目')
        await source.locator('.n-pagination-item').filter({hasText:/^2$/}).first().click()
        await p.waitForTimeout(200)
        const row = rows().nth(16)
        await row.locator('.n-checkbox').click()
        const state = () => source.evaluate(el => ({
          scroll: el.scrollTop, filter: el.querySelector('input').value,
          selected: [...el.querySelectorAll('tbody tr')].filter(r => r.querySelector('[aria-checked=true]')).map(r => r.innerText),
          page: el.querySelector('.n-pagination-item--active')?.innerText,
          width: el.clientWidth,
        }))
        const before = await state()
        assert(before.scroll > 0 && before.selected.length === 1 && before.page === '2', JSON.stringify(before))
        await row.locator('.overview-title').click()
        await drawer.locator('.detail-info').waitFor()
        assert(await p.locator('.desktop-shell').evaluate(el => el.inert))
        await p.waitForTimeout(250)
        if (process.env.QA_SHOTS) await p.screenshot({path:process.env.QA_SHOTS + '/drawer.png'})
        await drawer.locator('.related-books button').click()
        await drawer.getByText('单本示例777').waitFor()
        await drawer.locator('[data-action=previous]').click()
        await drawer.getByText('重命名与简介').click()
        await modal.waitFor()
        await p.keyboard.press('Escape')
        await modal.waitFor({state:'hidden'})
        assert(await drawer.isVisible())
        await drawer.locator('.expand').click()
        await drawer.locator('.detail-tabs button').last().click()
        await drawer.getByText('导出', {exact:true}).first().click()
        await p.keyboard.press('Escape')
        await drawer.waitFor({state:'hidden'})
        assert.deepEqual(await state(), before)
        await row.locator('.overview-title').click()
        await drawer.locator('.detail-info').waitFor()
        await p.mouse.click(20, 240)
        await drawer.waitFor({state:'hidden'})
        assert.deepEqual(await state(), before)
        assert.equal(await seen('get_favorites_overview'), 0)
        await nav('小说')
        await p.getByText('小说示例',{exact:true}).first().click()
        await drawer.locator('button.n-button--primary-type').first().click()
        await p.getByText('测试正文内容',{exact:true}).waitFor()
        const paragraph = p.locator('.novel-paragraph').first()
        const font = () => paragraph.evaluate(e=>parseFloat(getComputedStyle(e).fontSize))
        const initial = await font()
        await paragraph.dispatchEvent('wheel',{ctrlKey:true,deltaY:-120,bubbles:true,cancelable:true})
        await p.waitForTimeout(140)
        assert(await font() > initial)
        assert(await paragraph.evaluate(e=>e.scrollWidth <= e.clientWidth + 1))
        await p.keyboard.press('Escape')
        await p.getByText('测试正文内容',{exact:true}).waitFor({state:'hidden'})
        assert(await drawer.isVisible())
        await p.keyboard.press('Escape')
        await drawer.waitFor({state:'hidden'})
        assert(await p.locator('[data-page=novel]').isVisible())
        console.log('PASS drawer: scroll, filter, page, selection, expansion, backdrop, Esc and novel reader return')
      } else if (mode === 'single-menu-tools') {
        await nav('排行榜')
        await p.waitForTimeout(480)
        const context = async () => {
          await p.locator('img[data-cover-id="55"]:visible').first().click({ button: 'right' })
          await p.locator('.context-favorite:visible').waitFor()
          await p.waitForTimeout(180)
        }
        const choose = async label => p.getByText(label, { exact: true }).filter({ visible: true }).last().click()
        await context()
        await p.keyboard.press('Escape')
        await p.locator('.context-favorite:visible').waitFor({ state: 'hidden' })
        assert.equal(await seen('toggle_favorite'), 0)
        await context()
        await choose('加入临时收藏')
        await p.waitForFunction(() => calls.some(([k, a]) => k === 'local_shelf' && a.action.kind === 'add'))
        assert.equal(await p.evaluate(() => calls.find(([k,a]) => k === 'local_shelf' && a.action.kind === 'add')[1].action.book.id), 55)
        await context()
        await choose('收藏并同步加入收藏总览')
        await p.waitForTimeout(380)
        assert.equal(await seen('sync_overview_comic'), 1)
        assert.equal(await seen('toggle_favorite'), 0)
        await context()
        await choose('一键下载所有章节')
        await p.waitForTimeout(380)
        assert.equal(await seen('download_comic'), 1)
        await context()
        await choose('直接导出 CBZ')
        await p.waitForTimeout(380)
        assert.equal(await seen('export_cbz_without_download'), 1)
        assert.equal(await seen('sync_favorites_overview'), 0)
        console.log('PASS context cancel, temporary shelf, single sync, download and direct CBZ dispatch')
      } else if (mode.startsWith('single-menu')) {
        assert.equal(await p.locator('.shell-rail .nav-link').filter({ hasText: '全站评论' }).count(), 0)
        const tab = async (name) => {
          await nav(name)
          await p.waitForTimeout(400)
        }
        await tab('排行榜')
        const img = id => p.locator('img[data-cover-id="' + id + '"]:visible').first()
        const card = id => img(id).locator('xpath=ancestor::*[contains(concat(" ",normalize-space(@class)," ")," comic-card ")][1]')
        const badge = (id, key) => card(id).locator('.shelf-bookmark.' + key)
        const context = async id => {
          await img(id).click({ button: 'right' })
          await p.locator('.context-favorite:visible').waitFor()
          await p.waitForTimeout(180)
        }
        const choose = async name => p.getByText(name, { exact: true }).filter({ visible: true }).last().click()
        if (process.argv.includes('--matrix')) {
          await nav('设置')
          await p.locator('.utility-drawer nav button').filter({hasText:'界面'}).click()
          await require('./verify-appearance-matrix.cjs')(p,false)
          assert.deepEqual(errors,[])
          return
        }
        if (process.argv.includes('--effects')) {
          const settings = p.locator('.utility-drawer')
          await nav('设置')
          await settings.locator('nav button').filter({hasText:'界面'}).click()
          const chooseEffect = async name => settings.locator('.effects').getByRole('button',{name,exact:true}).click()
          await chooseEffect('经典')
          assert.equal(await p.locator('html[data-floating]').count(),0)
          await chooseEffect('现代悬浮')
          assert.equal(await p.locator('.shell-rail').evaluate(el=>getComputedStyle(el).borderRadius),'18px')
          await chooseEffect('玻璃效果')
          await settings.locator('.motion input').uncheck()
          assert.equal(await card(52).evaluate(el=>getComputedStyle(el).transitionDuration),'0s')
          await settings.locator('.motion input').check()
          await p.keyboard.press('Escape')
          await settings.waitFor({state:'hidden',timeout:8000})
          await img(52).hover()
          await p.waitForTimeout(230)
          assert.notEqual(await card(52).evaluate(el=>getComputedStyle(el).transform),'none')
          assert.equal(await card(52).evaluate(el=>getComputedStyle(el).backdropFilter),'none')
          if(process.env.QA_SHOTS) await p.screenshot({path:process.env.QA_SHOTS+'/desktop-effects.png'})
          await img(52).click()
          await p.locator('.detail-drawer').waitFor()
          assert.notEqual(await p.locator('.detail-drawer').evaluate(el=>getComputedStyle(el).backgroundImage),'none')
          await p.locator('.detail-drawer [data-action=back]').click()
          await p.locator('.detail-drawer').waitFor({state:'hidden'})
          assert.deepEqual(errors,[])
          console.log('PASS desktop effects, hover, motion toggle and detail drawer')
          return
        }
        if (process.argv.includes('--palette')) {
          const reader = await p.context().newPage()
          reader.setDefaultTimeout(3200)
          reader.on('pageerror', e => errors.push(e.message))
          await reader.goto('http://shelf.localhost/?reader')
          await reader.waitForFunction(() => calls.some(([name]) => name === 'get_reader_window_target'))
          // Interact with the settings window while the reader observes storage changes.
          await p.bringToFront()
          p.setDefaultTimeout(10000)
          await nav('设置')
          const drawer = p.locator('.utility-drawer')
          await drawer.locator('nav button').filter({hasText:'界面'}).click()
          for (const [name,id] of [['经典浅色','light'],['经典深色','dark'],['午夜黑粉','midnight'],['晨雾白青','mist']]) {
            await drawer.getByRole('button',{name,exact:true}).click()
            for (const page of [p,reader]) await page.locator('html[data-shelf-theme='+id+']').waitFor({state:'attached'})
            for (const [n,key,color] of [[52,'orange','255, 146, 43'],[53,'blue','96, 179, 255'],[54,'purple','193, 146, 255']])
              assert.equal(await badge(n,key).evaluate(el=>getComputedStyle(el).color),'rgb('+color+')')
          }
          await p.keyboard.press('Escape')
          await drawer.waitFor({state:'hidden',timeout:8000})
          await reader.close()
          await tab('收藏总览')
          await p.locator('.overview-library').waitFor()
          assert.equal(await p.locator('.desktop-shell').evaluate(el=>getComputedStyle(el).backgroundColor),'rgb(243, 251, 250)')
          assert.deepEqual(errors,[])
          console.log('PASS desktop palettes, bookmark colors, overview and reader window sync')
          return
        }
        if (mode === 'single-menu-grid') {
          const views = p.locator('.browse-layout:visible')
          await views.getByTitle('列表模式').click()
          await card(52).locator('.comic-info').waitFor()
          assert(await card(52).evaluate(el => el.classList.contains('comic-list')))
          await views.getByTitle('网格模式').click()
          await card(52).locator('.comic-more').click()
          await p.locator('.context-favorite:visible').waitFor()
          await p.keyboard.press('Escape')
        }
        await badge(52, 'orange').waitFor()
        await badge(53, 'blue').waitFor()
        await badge(54, 'purple').waitFor()
        if (process.env.QA_SHOTS && mode === 'single-menu-grid') {
          await card(55).click({ button: 'right', position: { x: 138, y: 50 } })
          await p.waitForTimeout(350)
          await p.screenshot({ path: process.env.QA_SHOTS + '/three-colors.png' })
          await p.keyboard.press('Escape')
          await p.waitForTimeout(300)
        }
        await p.evaluate(() => window.externalMark('2', 54, false))
        await badge(54, 'blue').waitFor()
        await p.evaluate(() => window.externalMark('2', 54, true))
        await badge(54, 'purple').waitFor()
        await p.evaluate(() => window.externalMark('1', 54, false))
        await badge(54, 'orange').waitFor()
        assert.equal(await seen('toggle_favorite'), 0)
        assert.equal(await card(55).locator('.shelf-bookmark').count(), 0)
        assert.equal(await seen('get_comic'), 0)
        await context(53)
        assert.equal(await p.locator('.context-favorite:visible').innerText(), '收藏到全部')
        await choose('收藏到全部')
        await badge(53, 'purple').waitFor()
        await card(53).hover()
        await card(53).locator('.icon-button[title^="已收藏"]').click()
        await choose('取消收藏')
        await badge(53, 'blue').waitFor()
        await card(55).hover()
        await card(55).locator('.icon-button[title="收藏"]').click()
        await choose('收藏到全部')
        await badge(55, 'orange').waitFor()
        await context(55)
        assert.equal(await p.locator('.context-favorite:visible').innerText(), '已收藏 · 取消当前账号收藏')
        assert.equal(await p.locator('.context-favorite:visible').evaluate(el => getComputedStyle(el).color), 'rgb(233, 132, 33)')
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/' + mode + '.png' })
        await choose('已收藏 · 取消当前账号收藏')
        await badge(55, 'orange').waitFor({ state: 'hidden' })
        await context(55)
        await choose('跨账号收藏')
        await modal.getByText('甲', { exact: true }).click()
        await modal.getByRole('button', { name: '仍然继续' }).click()
        await badge(55, 'blue').waitFor()
        assert.equal(await card(55).locator('.icon-button[title="收藏"]').count(), 1)
        assert.deepEqual(await p.evaluate(() => calls.filter(([k]) => k === 'toggle_favorite').map(([,a]) => [a.comicId, a.accountUid, a.desired])),
          [[53, '2', true], [53, '2', false], [55, '2', true], [55, '2', false]])
        // Let the cross-account overlay finish its exit animation before the next right click.
        await modal.waitFor({ state: 'hidden' })
        await p.waitForTimeout(520)
        await p.evaluate(() => { window.rejectToggle = true })
        await context(55)
        await choose('收藏到全部')
        await p.waitForTimeout(300)
        await badge(55, 'blue').waitFor()
        assert.equal(await seen('toggle_favorite'), 5)
        assert.equal(await seen('sync_favorites_overview'), 0)
        await tab('收藏夹')
        await click('本页全选')
        assert.equal(await p.locator('.favorite-card-select[aria-checked="true"]').count(), 1)
        await click('清空选择')
        assert.equal(await p.locator('.favorite-card-select[aria-checked="true"]').count(), 0)
        await context(51)
        await choose('勾选这本漫画')
        const check = card(51).locator('.favorite-card-select')
        await check.click()
        assert.equal(await check.getAttribute('aria-checked'), 'false')
        await check.click()
        assert.equal(await seen('get_comic'), 0)
        if (mode === 'single-menu-grid') {
          await p.setViewportSize({ width: 600, height: 720 })
          await card(51).hover()
          await p.waitForTimeout(230)
          const controls = ['.favorite-card-select', '.single-overview', '.shelf-bookmark', '.comic-dock']
          const boxes = await Promise.all(controls.map(key => card(51).locator(key).boundingBox()))
          assert((await card(51).boundingBox()).width < 80)
          if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/compact-eight.png' })
          await p.setViewportSize({ width: 1000, height: 800 })
          for (const [i, a] of boxes.entries()) {
            for (const b of boxes.slice(i + 1)) {
              assert(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y, JSON.stringify(boxes))
            }
          }
        }
        assert.equal(await p.locator('.favorite-card-select[aria-checked="true"]').count(), 1)
        assert.equal(await seen('sync_overview_comic'), 0)
        await tab('排行榜')
        await p.getByText('最近更新', { exact: true }).filter({ visible: true }).first().click()
        await p.waitForFunction(() => calls.some(([cmd,a]) => cmd === 'get_ranking' && a.order === 'mr' && a.page === 1 && a.category === '0'))
        await img(52).click()
        await p.locator('[data-action=back]').click()
        await img(53).click()
        await p.waitForTimeout(1050)
        assert(await p.locator('.detail-drawer').filter({hasText: '单本示例53'}).count() >= 1)
        assert.equal(await seen('get_comic'), 2)
        // Close the earlier simulated write-failure notice before testing the bottom-right reply button.
        const notice = p.locator('.n-notification__close:visible').last()
        if (await notice.isVisible()) await notice.click()
        await p.getByRole('button', { name: '评论', exact: true }).first().click()
        const comments = p.locator('.n-drawer:visible')
        await comments.getByText('桌面评论样本').click()
        await comments.getByText('回复 读者', { exact: true }).waitFor()
        await comments.locator('textarea:visible').first().waitFor()
        await comments.locator('[title="取消回复"]').click()
        await comments.getByText('回复 读者', { exact: true }).waitFor({ state: 'hidden' })
        assert.equal(await seen('send_comment'), 0)
        console.log('PASS', mode, 'three colors, both directions, cross-account, failed write, selection, old detail discarded')
      } else if (mode === 'single-cross') {
        await nav('排行榜')
        await p.waitForTimeout(400)
        const star = p.locator('.icon-button[title="收藏"]:visible').first()
        await star.click()
        await p.getByText('跨账号收藏', { exact: true }).last().click()
        await modal.getByText('1899 / 2000').waitFor()
        assert((await modal.innerText()).includes('乙 (2)'))
        assert(await modal.getByRole('button', { name: '仍然继续' }).isDisabled())
        assert.equal(await modal.locator('.profile-row.offline').count(), 1)
        await click('重新读取各账号收藏数量')
        await modal.getByText('1900 / 2000').waitFor()
        await modal.getByText('甲', { exact: true }).click()
        await modal.locator('.profile-row.chosen .n-radio--checked').waitFor()
        await p.waitForTimeout(220)
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/cross15.png' })
        await click('仍然继续')
        await p.getByText('已收藏到 甲 并加入总览').waitFor()
        assert.equal(await seen('toggle_favorite'), 0)
        assert.equal(await seen('sync_favorites_overview'), 0)
        assert.equal(await seen('cross_favorite_add'), 1)
        assert.deepEqual(await p.evaluate(() => calls.find(([k]) => k === 'cross_favorite_add')[1]), { comicId: 52, accountUid: '1' })
        assert.deepEqual(await p.evaluate(() => calls.filter(([k]) => k === 'cross_favorite_options').map(c => c[1].refresh)), [false, true])
        assert(await star.isVisible())
        await modal.waitFor({ state: 'hidden' })
        await star.click()
        await p.getByText('跨账号收藏', { exact: true }).last().click()
        await modal.getByText('乙', { exact: true }).click()
        await modal.getByRole('button', { name: '取消' }).click()
        await modal.waitFor({ state: 'hidden' })
        assert.equal(await seen('cross_favorite_add'), 1)
        assert.equal(await seen('cross_favorite_options'), 3)
        console.log('PASS cached counts, manual refresh, offline profile, duplicate warning, isolated destination')
      } else if (mode.startsWith('notes')) {
        const item = () => p.locator(mode === 'notes' ? 'tbody tr' : '.overview-card').filter({ hasText: '条目11' })
        await item().click({ button: 'right' })
        await p.locator('.n-dropdown-option').filter({ hasText: '重命名与简介' }).last().click()
        await modal.locator('input').fill('Blue Sea')
        await modal.locator('textarea').fill('第一行\n特别感想')
        if (process.env.QA_SHOTS && mode === 'notes-grid') {
          await p.waitForTimeout(280)
          await p.screenshot({ path: process.env.QA_SHOTS + '/notes15.png' })
        }
        await modal.getByRole('button', { name: '保存' }).click()
        await modal.waitFor({ state: 'hidden' })
        const search = p.locator('[data-page=favorites-overview] input').first()
        for (const query of ['bLuE', '特别感想', '条目11']) {
          await search.fill(query)
          await p.waitForTimeout(100)
          assert.equal(await item().count(), 1)
          assert.equal(await p.locator('.note-link:visible').count(), 1)
          assert((await item().innerText()).includes('Blue Sea'))
        }
        await item().locator('.note-link').click()
        assert.equal(await modal.locator('textarea').inputValue(), '第一行\n特别感想')
        await modal.locator('input').fill('')
        await modal.locator('textarea').fill('')
        await modal.getByRole('button', { name: '保存' }).click()
        await modal.waitFor({ state: 'hidden' })
        assert(!(await item().innerText()).includes('Blue Sea'))
        assert.equal(await seen('save_overview_note'), 2)
        assert.equal(await seen('toggle_favorite'), 0)
        console.log('PASS alias, original, multiline description, search and clear', mode)
      } else if (mode === 'many-covers') {
        await click('补齐封面 (104)')
        await click('停止补图')
        await p.waitForTimeout(600)
        const batches = () =>
          p.evaluate(() => calls.filter(([k]) => k === 'fetch_overview_covers').map(([, args]) => args.ids))
        assert.equal((await batches()).length, 1)
        assert.equal((await batches())[0].length, 8)
        await click('补齐封面 (96)')
        await p.waitForFunction(() => document.body.innerText.includes('本次已保存 96 张封面'))
        const ids = (await batches()).flat()
        assert.equal(ids.length, 104)
        assert.equal(new Set(ids).size, 104)
        assert.equal(await p.locator('.overview-card').count(), 40)
        assert(
          await p
            .locator('[data-page=favorites-overview] section')
            .first()
            .evaluate((el) => el.scrollWidth <= el.clientWidth + 1),
        )
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/narrow13.png' })
        console.log('PASS 104 covers, 40 per page, stop and resume with no repeated requests, narrow layout')
      } else if (mode === 'single-grid') {
        await nav('收藏夹')
        await p.waitForTimeout(430)
        const card = p.locator('.single-overview.on-cover:visible').first()
        await card.locator('..').hover()
        await p.waitForTimeout(260)
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/grid14.png' })
        await reset()
        await p.evaluate(() => (window.singleFailure = { outcome: 'notFavorite', hidden: false, cover: false }))
        await card.click()
        await p
          .getByText(/当前账号未收藏此漫画/)
          .first()
          .waitFor()
        await p.evaluate(() => (window.singleFailure = { outcome: 'already', hidden: true, cover: false }))
        await card.click()
        await p
          .getByText(/仍在「已隐藏」中.*封面未能保存/)
          .first()
          .waitFor()
        await p.evaluate(() => (window.singleFailure = { outcome: 'localFailed', hidden: false, cover: false }))
        await card.click()
        await p
          .getByText(/本地总览保存失败/)
          .first()
          .waitFor()
        assert.equal(await seen('sync_overview_comic'), 3)
        assert.equal(await seen('toggle_favorite'), 0)
        assert.equal(await seen('get_favorite_folder'), 0)
        assert.equal(await seen('sync_favorites_overview'), 0)
        assert.equal(await p.locator('.favorite-card-select[aria-checked="true"]').count(), 0)
        console.log(
          'PASS grid, stale state, hidden, thumbnail failure, local write failure, no checkbox or account changes',
        )
      } else if (mode === 'single') {
        const tab = async (name) => {
          await p.locator('.n-message').first().waitFor({ state: 'hidden', timeout: 7500 })
          await nav(name)
          await p.waitForTimeout(360)
        }
        await tab('收藏夹')
        const card = p.locator('.single-overview.on-cover:visible').first()
        await card.locator('..').hover()
        await p.waitForTimeout(250)
        assert.equal(await card.evaluate((el) => getComputedStyle(el).opacity), '1')
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/single14.png' })
        await reset()
        await card.click()
        await p.getByText('已同步进收藏总览', { exact: true }).first().waitFor()
        const callsOne = () =>
          p.evaluate(() => calls.filter(([cmd]) => cmd === 'sync_overview_comic').map(([, args]) => args))
        assert.deepEqual(await callsOne(), [{ comicId: 51, accountUid: '2', action: 'sync', folder: null }])
        assert.equal(await seen('get_favorite_folder'), 0)
        await card.click()
        await p.getByText('此漫画已经加入收藏总览', { exact: true }).first().waitFor()
        await p.locator('.n-select:visible').filter({ hasText: /全部/ }).first().click()
        await p.getByText('单本测试夹', { exact: true }).last().click()
        await p.waitForTimeout(320)
        await card.click()
        await p.waitForTimeout(260)
        assert.equal((await callsOne()).at(-1).folder.FID, '7')
        await click('全部列出')
        await p.locator('.favorite-list-row .single-overview:visible').first().click()
        await p.waitForTimeout(260)
        assert((await p.locator('body').innerText()).includes('已选中 0 本'))
        assert.equal((await callsOne()).length, 4)
        await tab('排行榜')
        const star = p.locator('.icon-button[title="收藏"]:visible').first()
        await star.locator('..').hover()
        await star.click()
        const add = p.getByText('收藏并同步加入收藏总览', { exact: true }).last()
        await add.waitFor()
        await p.waitForTimeout(250)
        assert(await p.getByText('收藏到全部', { exact: true }).last().isVisible())
        assert(await p.getByText('加入临时收藏', { exact: true }).last().isVisible())
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/add14.png' })
        await add.click()
        await p.getByText('已收藏并同步加入收藏总览', { exact: true }).first().waitFor()
        assert.deepEqual((await callsOne()).at(-1), { comicId: 52, accountUid: '2', action: 'add', folder: null })
        const filled = p.locator('.icon-button[title^="已收藏"]:visible').first()
        await filled.click()
        await p.getByText('同步进收藏总览', { exact: true }).last().click()
        await p.waitForTimeout(270)
        assert.equal((await callsOne()).at(-1).action, 'sync')
        for (const cmd of [
          'sync_favorites_overview',
          'toggle_favorite',
          'sync_favorite_folder',
          'build_favorites_index',
          'next_overview_removal',
        ])
          assert.equal(await seen(cmd), 0)
        await tab('收藏总览')
        assert((await rows().first().innerText()).includes('单本示例52'))
        assert.equal(await rows().filter({ hasText: '单本示例52' }).count(), 1)
        console.log(
          'PASS individual sync from cover and long list, folder hint, duplicate feedback, add and sync star menu, no full scans',
        )
      } else if (mode === 'cards') {
        const cards = p.locator('.overview-card')
        await p.getByTitle('已确认重复收藏', { exact: true }).click()
        assert.equal(await cards.count(), 1)
        await p.getByTitle('档案中仅一个账号收藏', { exact: true }).click()
        assert.equal(await cards.count(), 2)
        await p.getByTitle('全部收藏记录', { exact: true }).click()
        await cards.filter({ hasText: '条目11' }).getByText('标签3', { exact: true }).click()
        assert.equal(await cards.count(), 1)
        await click('清除筛选')
        assert.equal(await cards.count(), 4)
        await click('账号状态')
        await p.locator('.library-panel .n-tag').first().waitFor()
        await click('账号状态')
        assert.equal(await cards.count(), 4)
        assert.equal(await seen('fetch_overview_covers'), 0)
        await click('补齐封面 (4)')
        await p.waitForFunction(() => document.querySelectorAll('.cover-open img').length === 4)
        assert.equal(await seen('fetch_overview_covers'), 1)
        assert.deepEqual(
          await p.evaluate(() => calls.find(([k]) => k === 'fetch_overview_covers')[1].ids.sort()),
          [11, 22, 33, 44],
        )
        assert.equal(await cards.locator('.edit-tag').count(), 3)
        assert.equal(await cards.locator('.owners-badge').count(), 1)
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/cards13.png' })
        await cards.filter({ hasText: '条目11' }).locator('.cover-check').click()
        await click('本地隐藏')
        await p.getByTitle('已隐藏的漫画', { exact: true }).click()
        assert.equal(await cards.count(), 1)
        await cards.first().locator('.cover-check').click()
        await click('恢复显示')
        await p.getByTitle('全部收藏记录', { exact: true }).click()
        await click('表格')
        assert.equal(await rows().count(), 4)
        assert.equal(await rows().locator('img').count(), 4)
        await click('卡片')
        await click('档案管理')
        await click('刷新本地档案')
        assert.equal(await seen('fetch_overview_covers'), 1)
        await click('清空本地总览')
        await p.locator('.n-dialog__action button').first().click()
        await p.waitForTimeout(340)
        assert.equal(await seen('clear_favorites_overview'), 0)
        await click('清空本地总览')
        await p.locator('.n-dialog__action button').last().click()
        await p.waitForTimeout(370)
        assert.equal(await cards.count(), 0)
        await click('刷新本地档案')
        assert.equal(await cards.count(), 0)
        assert.equal(await seen('clear_favorites_overview'), 1)
        for (const cmd of [
          'toggle_favorite',
          'sync_favorites_overview',
          'next_overview_removal',
          'edit_local_classification',
          'sync_favorite_folder',
        ])
          assert.equal(await seen(cmd), 0)
        console.log('PASS offline cover reuse, both layouts, hidden shortcut, local-only clear with cancel and confirm')
      } else if (mode === 'auto-covers') {
        await click('同步当前账号')
        await p.waitForFunction(() => document.querySelectorAll('.cover-open img').length === 3)
        assert.deepEqual(
          await p.evaluate(() => calls.find(([k]) => k === 'fetch_overview_covers')[1].ids.sort()),
          [11, 33, 44],
        )
        await click('同步当前账号')
        await p.waitForTimeout(750)
        assert.equal(await seen('fetch_overview_covers'), 1)
        await click('补齐封面 (1)')
        assert.equal(await seen('fetch_overview_covers'), 2)
        console.log('PASS sync downloads only confirmed covers of current profile, no duplicate, manual fill remaining')
      } else if (mode === 'sync') {
        await click('同步当前账号')
        await p
          .getByText(/第 2\/3 段.*第 13\/25 页/)
          .first()
          .waitFor()
        await p
          .getByText(/每页条数 20 → 3，总数 23 → 23/)
          .first()
          .waitFor()
        assert(!(await p.locator('body').innerText()).includes('重试后仍有'))
        await click('同步当前账号')
        await p
          .getByText(/重试后仍有 1 页没有新数据/)
          .first()
          .waitFor()
        assert((await p.locator('body').innerText()).includes('总数 23 → 25'))
        await click('同步当前账号')
        await p
          .getByText(/首页漫画已变化，原档案未变/)
          .first()
          .waitFor()
        assert.equal(await rows().count(), 4)
        assert.equal(await seen('sync_favorites_overview'), 3)
        for (const cmd of [
          'toggle_favorite',
          'sync_favorite_folder',
          'next_overview_removal',
          'prepare_overview_removal',
          'build_favorites_index',
        ])
          assert.equal(await seen(cmd), 0)
        console.log(
          'PASS segmented progress, independent page size and total diagnostics, partial and aborted sync preserve previous view',
        )
      } else if (mode === 'retry-cleanup') {
        await select()
        await click('智能清理重复收藏')
        await modal.getByRole('button', { name: '上移乙' }).click()
        await click('预览清理结果')
        await acknowledge()
        await click('确认清理重复收藏')
        await click('仅重试失败项')
        await modal.locator('.keep').waitFor()
        assert.deepEqual(await lastScope(), { kind: 'retry', token: 'clean' })
        assert.deepEqual(await lastIDs(), [])
        assert((await modal.locator('.keep').innerText()).includes('乙 (2)'))
        assert(await p.getByRole('button', { name: '确认清理重复收藏' }).isDisabled())
        assert.equal(await modal.getByText('返回调整').count(), 0)
        await acknowledge()
        await click('确认清理重复收藏')
        await p.waitForTimeout(320)
        assert.equal(await seen('next_overview_removal'), 2)
        assert.equal(await first().count(), 1)
        console.log('PASS failed cleanup maintains keeper on retry, requires a new confirmation')
      } else if (mode === 'picked') {
        await select()
        await click('同步取消收藏')
        await modal.getByText('指定账号', { exact: true }).click()
        assert(await p.getByRole('button', { name: '预览取消范围' }).isDisabled())
        await modal.locator('.account-row .n-checkbox').first().click()
        await click('预览取消范围')
        await modal.getByText('返回调整').waitFor()
        assert.deepEqual(await lastScope(), { kind: 'selected', uids: ['1'] })
        assert(!(await modal.innerText()).includes('乙 (2)'))
        await click('返回调整')
        await modal.getByText('仅当前账号', { exact: true }).click()
        await click('预览取消范围')
        await modal.getByText('返回调整').waitFor()
        assert.deepEqual(await lastScope(), { kind: 'current' })
        await click('返回调整')
        await modal.getByText('指定账号', { exact: true }).click()
        await click('预览取消范围')
        await acknowledge()
        await click('确认同步取消')
        await p.waitForTimeout(460)
        assert.equal(await seen('next_overview_removal'), 1)
        assert.deepEqual(await lastScope(), { kind: 'selected', uids: ['1'] })
        console.log('PASS selected, empty blocked, current, back, scoped confirmation')
      } else if (mode === 'smart') {
        await click('智能清理重复收藏')
        await modal.getByRole('button', { name: '上移乙' }).click()
        assert((await modal.locator('.account-row').first().innerText()).includes('乙'))
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/priority12.png' })
        await click('预览清理结果')
        await modal.getByText('返回调整').waitFor()
        assert.deepEqual(await lastScope(), { kind: 'duplicates', priority: ['2', '1'], merge: true })
        assert.deepEqual(await lastIDs(), [11])
        assert((await modal.locator('.keep').innerText()).includes('乙 (2)'))
        assert((await modal.locator('.book').first().innerText()).includes('甲 (1)'))
        if (process.env.QA_SHOTS) await p.screenshot({ path: process.env.QA_SHOTS + '/preview12.png' })
        assert.equal(await seen('next_overview_removal'), 0)
        await click('返回调整')
        await modal.locator('.n-checkbox').last().click()
        await click('预览清理结果')
        await modal.getByText('返回调整').waitFor()
        assert.equal((await lastScope()).merge, false)
        assert(await p.getByRole('button', { name: '确认清理重复收藏' }).isDisabled())
        await click('取消')
        await select()
        await click('智能清理重复收藏')
        await modal.getByRole('button', { name: '上移乙' }).click()
        await click('预览清理结果')
        await acknowledge()
        await click('确认清理重复收藏')
        await p.waitForTimeout(500)
        assert.equal(await seen('next_overview_removal'), 1)
        assert.equal(await seen('toggle_favorite'), 0)
        assert.equal(await seen('sync_favorites_overview'), 0)
        console.log(
          'PASS priority order, filtered scope, explicit selection, preview, merge option, cancel and cleanup',
        )
      } else if (mode === 'stop') {
        await p.evaluate(() => (window.failLogin = true))
        await p.keyboard.press('F5')
        await p.waitForTimeout(480)
        assert((await p.locator('body').innerText()).includes('刷新未完成'))
        assert.equal(await seen('get_favorite_folder'), 0)
        assert.equal(await seen('get_ranking'), 1)
        assert.equal(await seen('login'), 0)
        assert.equal(await seen('logout'), 0)
        assert.equal(await rows().count(), 4)
        await p.evaluate(() => (window.failLogin = false))
        await select()
        await click('同步取消收藏')
        await click('预览取消范围')
        await p.waitForTimeout(350)
        await p.locator('.n-modal .n-checkbox').last().click()
        await click('确认同步取消')
        await p.getByRole('button', { name: '停止后续操作' }).click()
        await p.waitForTimeout(1300)
        assert.equal(await seen('next_overview_removal'), 1)
        assert((await p.locator('body').innerText()).includes('未处理 1'))
        console.log(
          'PASS offline session preserves UI, refresh independent, no relogin or logout, stop leaves later account untouched',
        )
      } else if (mode === 'unexpected') {
        await select()
        await click('同步取消收藏')
        await click('预览取消范围')
        await p.waitForTimeout(320)
        await p.locator('.n-modal .n-checkbox').last().click()
        await click('确认同步取消')
        await p.waitForTimeout(650)
        assert.equal(await seen('next_overview_removal'), 1)
        assert.equal(await first().count(), 1)
        assert((await p.locator('body').innerText()).includes('Unexpected server response'))
        console.log('PASS unexpected server action halts further requests')
      } else {
        await p.keyboard.press('F5')
        await p.waitForTimeout(500)
        assert((await p.locator('body').innerText()).includes('刷新完成'))
        for (const name of [
          'get_favorite_folder',
          'get_ranking',
          'get_weekly_info',
          'get_categories',
          'get_user_profile',
          'get_serialization',
          'get_notifications',
          'get_favorites_overview',
        ])
          assert((await seen(name)) > 0, name)
        for (const name of [
          'sync_favorites_overview',
          'toggle_favorite',
          'sync_favorite_folder',
          'build_favorites_index',
          'next_overview_removal',
        ])
          assert.equal(await seen(name), 0)
        await click('刷新')
        await p.waitForTimeout(350)
        assert.equal(await seen('get_ranking'), 2)
        await reset()
        await select()
        await click('本地隐藏')
        await p.waitForTimeout(140)
        assert.equal(await rows().count(), 3)
        await click('档案管理')
        await click('刷新本地档案')
        await p.waitForTimeout(120)
        assert.equal(await rows().count(), 3)
        assert.equal(await seen('toggle_favorite'), 0)
        assert.equal(await seen('prepare_overview_removal'), 0)
        await p.getByTitle('已隐藏的漫画', { exact: true }).click()
        await p.waitForTimeout(250)
        assert.equal(await rows().count(), 1)
        await select()
        await click('恢复显示')
        await p.waitForTimeout(130)
        assert.equal(await rows().count(), 0)
        await p.getByTitle('全部收藏记录', { exact: true }).click()
        await p.waitForTimeout(240)
        assert.equal(await rows().count(), 4)
        await select()
        const search = p.locator('[data-page=favorites-overview] input').first()
        await search.fill('条目22')
        await p.waitForTimeout(180)
        for (const name of ['同步取消收藏','批量下载','复制到当前账号']) {
          assert(await p.getByRole('button', { name, exact: true }).isDisabled(), name)
        }
        await search.fill('')
        await p.waitForTimeout(180)
        await click('同步取消收藏')
        await click('预览取消范围')
        await p.waitForTimeout(280)
        const confirm = p.getByRole('button', { name: '确认同步取消', exact: true })
        assert(await confirm.isDisabled())
        assert((await modal.innerText()).includes('可能失去最后一份收藏'))
        assert.deepEqual(await lastScope(), { kind: 'all', uids: ['1', '2'] })
        assert.equal(await seen('next_overview_removal'), 0)
        assert((await p.locator('body').innerText()).includes('甲 (1)、乙 (2)'))
        await click('取消')
        await p.waitForTimeout(320)
        assert.equal(await seen('next_overview_removal'), 0)
        await click('同步取消收藏')
        await click('预览取消范围')
        await p.waitForTimeout(350)

        const ack = () => p.locator('.n-modal .n-checkbox').last().click()
        await ack()
        await confirm.click()
        await p.waitForTimeout(860)
        assert.equal(await seen('next_overview_removal'), 2)
        assert((await p.locator('body').innerText()).includes('失败 1'))
        assert.equal(await first().count(), 1)
        await click('仅重试失败项')
        await modal.getByText('确认同步取消').waitFor()
        assert.deepEqual(await lastScope(), { kind: 'retry', token: 'plan' })
        await p.waitForTimeout(350)
        await ack()
        await confirm.click()
        await p.waitForTimeout(670)
        assert.equal(await first().count(), 0)
        assert.equal(await seen('next_overview_removal'), 3)
        assert.equal(await seen('toggle_favorite'), 0)
        assert.equal(await seen('sync_favorites_overview'), 0)
        console.log(
          'PASS 6.3.2 F5/button read-only, local hide and restore, filtered selection protected, acknowledgement, cancel, failure, retry only and refresh',
        )
      }
      assert.deepEqual(errors, [])
      await p.close()
    }
  } finally {
    await browser.close()
  }
})().catch((e) => {
  console.error(e)
  process.exitCode = 1
})
