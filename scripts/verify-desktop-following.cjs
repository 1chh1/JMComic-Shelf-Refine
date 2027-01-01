const assert = require('node:assert/strict')
module.exports = async (p,nav) => {
  p.setDefaultTimeout(5500)
  await p.setViewportSize({width:1440,height:920})
  // Fictional illustrated covers keep screenshots independent of the real site.
  await p.route('http://comic.localhost/cover/**', route => {
    const id=Number(new URL(route.request().url()).pathname.split('/').at(-1))
    const [sky,hill,base]=[['#f7cfb5','#da816e','#65334d'],['#c1e3df','#5a91aa','#15445d'],
      ['#ddd6ef','#9389b9','#483467'],['#cee2c7','#699c83','#204b49'],['#ffe6ad','#da975d','#783c38']][id%5]
    const body=`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 150 200" width="300" height="400">
      <rect width="150" height="200" fill="${sky}"/><circle cx="${30+id%91}" cy="${54+id%40}" r="23" fill="#fff5d5"/>
      <path d="M0 120L${17+id%56} ${60+id%57}L118 135L150 97V200H0Z" fill="${hill}"/>
      <path d="M0 ${114+id%37}Q80 166 150 ${105+id%38}V200H0Z" fill="${base}"/>
      <path d="M0 165Q65 150 150 166M0 180Q50 163 150 179" stroke="${sky}" fill="none" opacity=".45"/>
      <text x="12" y="20" fill="${base}" font-size="10" letter-spacing="2">VOL. ${id%100}</text>
    </svg>`
    return route.fulfill({contentType:'image/svg+xml',body})
  })
  await p.evaluate(() => {
    const native = window.__TAURI_INTERNALS__
    const original = native.invoke
    const authors = ['南风绘社','小岛晴','千川','微光','青禾','水月','海风','秋空','银河','山岛','雪野','原点']
      .map((name,i)=>({name,followedAt:100-i}))
    const order = authors.map(a=>a.name)
    window.followCalls = []
    window.workCalls = []
    native.invoke = async (cmd,args) => {
      if(cmd==='author_following'){
        const r=args.request
        if(r.action==='set'){
          window.followCalls.push(r)
          if(r.following)authors.unshift({name:r.name,followedAt:200})
          else authors.splice(authors.findIndex(a=>a.name===r.name),1)
        }
        return {uid:'2',version:1,authors:structuredClone(authors)}
      }
      if(cmd==='author_works'){
        window.workCalls.push(args.name)
        const k=order.indexOf(args.name)
        const titles=['海岸线','晚风集','远山来信','风的旅人','月亮湾','向海去','岛屿日记','旧车站','晴空下','北极星']
        const n=k===1?3:k===0?80:10
        const second=args.request.page===2
        return { total:k===0?83:n, content:Array.from({length:second?3:n},(_,i)=>({
          id:second?70000-i:i===0&&(k===0||k===1)?99001:90000-k*100-i,
          author:i===0&&(k===0||k===1)?'南风绘社 / 小岛晴':args.name,
          name:titles[(i+Math.max(0,k))%10],updateAt:1798000000-i*86400,
        })).reverse()}
      }
      const value=await original(cmd,args)
      if(cmd==='get_comic')value.author=args.aid===99001?['南风绘社','新作者']:['独立作者']
      return value
    }
  })
  const shots=process.env.QA_SHOTS
  const shot=async name=>{
    if(!shots)return
    await p.locator('.n-message').first().waitFor({state:'hidden'})
    await p.waitForFunction(()=>[...document.querySelectorAll('.work-grid img')].filter(i=>i.getBoundingClientRect().height && i.getBoundingClientRect().top<innerHeight).every(i=>i.complete))
    await p.screenshot({path:shots+'/'+name+'.png'})
  }
  const pane=p.locator('[data-page=following]')
  const rows=pane.locator('.author-row')
  const first=rows.first()
  const grid=p.locator('[data-page=following-works]')
  const click=(root,name)=>root.getByRole('button',{name,exact:true}).first().click()
  const ready=async root=>root.locator('.tools .updated').waitFor()
  const ids=async root=>root.locator('article[data-jm]').evaluateAll(nodes=>nodes.map(el=>Number(el.dataset.jm)))
  const close=async()=>p.locator('.detail-drawer [data-action=back]').click()
  await nav('我的关注')
  await first.locator('article:nth-child(8)').waitFor()
  await ready(pane)
  assert.equal(await first.locator('article').count(),8)
  assert.equal(await rows.nth(1).locator('article').count(),3)
  assert.deepEqual((await ids(first)).slice(0,3),[99001,89999,89998])
  assert.deepEqual((await rows.locator('.name').allTextContents()).slice(0,3),['南风绘社','小岛晴','千川'])
  assert.equal(await rows.last().locator('article').count(),0)
  await shot('following')
  await first.locator('.open-work').first().click()
  const drawer=p.locator('.detail-drawer')
  await drawer.locator('.follow-control').waitFor()
  assert.equal(await drawer.getByText('收藏该作者').count(),0)
  await drawer.locator('.follow-control button').click()
  await p.getByText('＋ 新作者',{exact:true}).last().click()
  await drawer.getByText('已关注 2/2').waitFor()
  await close()
  await first.locator('.name').filter({hasText:'新作者'}).waitFor()
  await click(first,'已关注')
  await click(p.locator('.n-dialog'),'取消关注')
  await first.locator('.name').filter({hasText:'南风绘社'}).waitFor()
  await first.locator('.open-work').nth(1).click()
  await click(drawer,'关注作者')
  await click(drawer,'已关注')
  await click(p.locator('.n-dialog'),'取消关注')
  await drawer.locator('.follow-control').getByText('关注作者',{exact:true}).waitFor()
  await close()
  assert.deepEqual(await p.evaluate(()=>followCalls.map(a=>[a.name,a.following])),[['新作者',true],['新作者',false],['独立作者',true],['独立作者',false]])
  await pane.getByRole('searchbox').fill('小岛')
  assert.equal(await rows.count(),1)
  await p.evaluate(()=>window.workCalls=[])
  await p.keyboard.press('F5')
  await p.waitForFunction(()=>workCalls.length>0)
  assert.deepEqual(await p.evaluate(()=>window.workCalls),['小岛晴'])
  await pane.getByRole('searchbox').fill('')
  await click(first,'全部作品')
  await pane.locator('h2').filter({hasText:'南风绘社'}).waitFor()
  await ready(pane)
  assert.equal((await ids(pane)).length,40)
  await click(pane,'加载更多')
  assert.equal((await ids(pane)).length,80)
  await click(pane,'加载更多')
  await pane.locator('[data-jm="70000"]').waitFor()
  assert.equal((await ids(pane)).length,83)
  await click(pane,'返回')
  await rows.nth(4).scrollIntoViewIfNeeded()
  await rows.nth(4).locator('article').first().waitFor()
  const top=()=>pane.locator('.following-panel').evaluate(el=>el.scrollTop)
  // A lazy row above the target may finish loading between waitFor and click.
  // Measure the actual departure position, including any scroll anchoring.
  await rows.nth(4).locator('.name').evaluate(el=>el.addEventListener('click',()=>{
    window.departure=el.closest('.following-panel').scrollTop
  },{once:true,capture:true}))
  await rows.nth(4).locator('.name').click()
  const saved=await p.evaluate(()=>window.departure)
  assert(saved>0)
  await click(pane,'返回')
  await p.waitForFunction(y=>Math.abs(document.querySelector('[data-page=following] .following-panel').scrollTop-y)<3,saved)
  await nav('关注的作品')
  await ready(grid)
  await grid.locator('.open-work').first().waitFor()
  const result=await ids(grid)
  assert.equal(result[0],99001)
  assert.equal(new Set(result).size,result.length)
  assert.deepEqual(result,result.slice().sort((a,b)=>b-a))
  assert.equal(await grid.locator('[data-jm="99001"] .credits button').count(),2)
  await shot('feed')
  await grid.locator('[data-jm="99001"] .credits button').first().click()
  await grid.locator('h2').waitFor()
  await click(grid,'返回')
  await grid.locator('.open-work').nth(30).scrollIntoViewIfNeeded()
  const feedTop=()=>grid.locator('.following-panel').evaluate(el=>el.scrollTop)
  const before=await feedTop()
  await grid.locator('.open-work').nth(30).click()
  await drawer.locator('.follow-control').waitFor()
  await close()
  assert.equal(await feedTop(),before)
  await nav('我的关注')
  await p.setViewportSize({width:630,height:740})
  await p.locator('[data-action=theme]').click()
  await pane.locator('.following-panel').evaluate(el=>el.scrollTop=0)
  await p.waitForFunction(()=>document.querySelectorAll('[data-page=following] .author-row:first-of-type article').length<8)
  await first.locator('article').first().waitFor()
  assert(await first.evaluate(el=>el.scrollWidth<=el.clientWidth+1))
  await shot('narrow')
  assert.deepEqual(await p.evaluate(()=>calls.filter(([k])=>['toggle_favorite','ai_request','cross_favorite_add',
    'edit_local_classification','next_overview_removal','sync_favorites_overview','save_overview_note',
    'set_overview_hidden','sync_overview_comic'].includes(k)).map(([k])=>k)),[])
  console.log('PASS desktop author rows, follow/unfollow, selection, search, history, return offsets, feed dedup, narrow dark mode')
}
