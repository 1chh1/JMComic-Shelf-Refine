const assert = require('node:assert/strict')
module.exports = async (p, mobile, back) => {
  p.setDefaultTimeout(5500)
  await p.evaluate(() => {
    window.detailTags = ['測試標籤']
  })
  const field = p.locator(mobile ? '.search-input:visible' : '[data-page=search] .search-tools input').first()
  const open = () =>
    p
      .getByRole('button', { name: /^高级搜索/ })
      .first()
      .click()
  const panel = p.locator('.advanced:visible')
  const click = (name) => panel.getByRole('button', { name, exact: true }).click()
  const queries = () => p.evaluate(() => calls.filter(([k]) => k === 'search').map(([, a]) => a.keyword))
  await open()
  await click('校園')
  await click('眼鏡')
  await click('− 本次屏蔽')
  await click('全彩')
  await click('⊘ 长期屏蔽')
  await click('純愛')
  await click('开始搜索')
  await panel.waitFor({ state: 'hidden' })
  assert.deepEqual(await queries(), ['校園 +眼鏡 -全彩 -純愛'])
  assert.equal(await field.inputValue(), '校園 +眼鏡 -全彩')
  const card = p.getByText(mobile ? '旅行日记 77' : '单本示例11', { exact: true }).first()
  await card.click()
  await p.waitForFunction(() => JSON.parse(localStorage.getItem('search.tagLibrary.v1')).tags.includes('測試標籤'))
  if (mobile) await back()
  else await p.locator('.detail-drawer [data-action=back]').click()
  if (mobile) {
    await field.fill('测试焦点')
    await open()
    await panel.waitFor()
    await back()
    await panel.waitFor({ state: 'hidden' })
  }
  await field.fill('夏'.repeat(37))
  await field.press('Enter')
  await p.waitForTimeout(200)
  assert.equal((await queries()).length, 1)
  await open()
  await panel.getByLabel('本次搜索忽略长期屏蔽').check()
  await click('开始搜索')
  await panel.waitFor({ state: 'hidden' })
  assert.equal((await queries()).at(-1), '夏'.repeat(37))
  if(mobile) await p.locator('.pager:visible .pager-side').last().click()
  else await p.locator('[data-page=search] .n-pagination-item').getByText('2',{exact:true}).first().click()
  await p.waitForFunction(()=>calls.some(([k,a])=>k==='search'&&a.page===2&&a.keyword==='夏'.repeat(37)))
  await field.fill('旅行')
  await field.press('Enter')
  await p.waitForFunction(() => calls.some(([k, a]) => k === 'search' && a.keyword === '旅行 -純愛'))
  if (!mobile) {
    await card.waitFor()
    await field.fill('无结果')
    await field.press('Enter')
    await p.waitForFunction(() => calls.some(([k, a]) => k === 'search' && a.keyword === '无结果 -純愛'))
    await card.waitFor({ state: 'hidden' })
  }
  await open()
  await panel.getByLabel('搜索标签').fill('测试标签')
  await panel.getByText('測試標籤', { exact: true }).waitFor()
  if (mobile) {
    await back()
    await panel.waitFor({ state: 'hidden' })
  }
  if (!mobile) {
    await p.keyboard.press('Escape')
    await panel.waitFor({state:'hidden'})
    await field.fill('普通 搜索')
    await p.getByRole('button',{name:'多标签精确搜索',exact:true}).click()
    await field.press('Enter')
    await p.waitForFunction(()=>calls.filter(([k,a])=>k==='search'&&['普通 -純愛','搜索 -純愛'].includes(a.keyword)).length>=2)
  }
  console.log(
    'PASS advanced page',
    mobile ? 'mobile' : 'desktop',
    'query, detail discovery, back, length, temporary override and next query',
  )
}
