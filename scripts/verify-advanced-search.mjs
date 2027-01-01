// Isolated Vue controls only. No application boot, user profile, network or dist output.
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { build } from 'vite'
import vue from '@vitejs/plugin-vue'

const { chromium } = createRequire(import.meta.url)('playwright-core')
const browser = await chromium.launch({ channel: 'msedge' })
try {
  for (const mobile of [false, true]) {
    const mode = mobile ? 'android' : 'production'
    const entry = 'search-smoke'
    const result = await build({
      mode,
      configFile: false,
      publicDir: false,
      logLevel: 'error',
      plugins: [
        vue(),
        {
          name: entry,
          enforce: 'pre',
          resolveId(id) {
            if (id === entry) return id
            if (id === '../store') return 'test-store'
            if (id === '@tauri-apps/api/core') return 'test-ipc'
          },
          load(id) {
            if (id === 'test-store') return 'export function useStore(){return {}}'
            if (id === 'test-ipc')
              return 'export async function invoke(name,{data}){if(data){window.file=data;return true}return window.file}'
            if (id === entry)
              return `
            import { createApp } from 'vue'
            import Panel from '/src/search/AdvancedSearch.vue'
            import * as lib from '/src/search/tagLibrary.ts'
            import * as api from '/src/search/advanced.ts'
            window.api={...lib,...api}
            createApp(Panel,{initial:'',ignored:false,onRun:(...args)=>window.last=args}).mount('#app')`
          },
        },
      ],
      build: {
        write: false,
        cssCodeSplit: false,
        minify: false,
        rollupOptions: { input: entry, output: { format: 'iife' } },
      },
    })
    const js = result.output.find((file) => file.type === 'chunk').code
    const css = result.output.find((file) => file.fileName.endsWith('.css')).source
    const page = await browser.newPage({ viewport: { width: mobile ? 390 : 640, height: 800 } })
    page.on('console', (m) => console.log(m.text().slice(0, 300)))
    page.on('pageerror', (e) => console.error(e))
    page.setDefaultTimeout(2500)
    await page.route('**/*', (route) => route.fulfill({ contentType: 'text/html', body: '<div id="app"></div>' }))
    await page.goto('http://localhost/')
    async function mount() {
      await page.reload()
      await page.addStyleTag({ content: css })
      await page.addScriptTag({ content: js })
    }

    await mount()
    const click = (name) => page.getByRole('button', { name, exact: true }).click()
    const search = page.getByLabel('搜索标签')
    assert.equal(await page.locator('section button').count(), 47)
    assert.deepEqual(
      await page.evaluate(() => {
        const { planSearch, discover, library } = window.api
        discover(['測試', '测试', 'Test', 'TEST'])
        return [
          library.value.tags,
          ...[39, 40, 41].map((n) => !!planSearch('甲'.repeat(n - 4), ['眼鏡']).error),
          planSearch('旅行', ['眼鏡']).query,
          planSearch('旅行', ['眼鏡'], true).query,
          planSearch('JM12345', ['眼鏡']).query,
          !!planSearch('-全彩', []).error,
        ]
      }),
      [['測試', 'Test'], false, false, true, '旅行 -眼鏡', '旅行', 'JM12345', true],
    )
    await search.fill('校园')
    await click('校園')
    await search.fill('眼镜')
    await click('眼鏡')
    await click('− 本次屏蔽')
    await search.fill('全彩')
    await click('全彩')
    await click('⊘ 长期屏蔽')
    await search.fill('纯爱')
    await click('純愛')
    await click('开始搜索')
    assert.deepEqual(await page.evaluate(() => window.last), ['校園 +眼鏡 -全彩', false])
    await page.locator('summary').first().click()
    assert.equal(await page.locator('code').textContent(), '校園 +眼鏡 -全彩 -純愛')
    await mount()
    assert.deepEqual(await page.evaluate(() => window.api.library.value.blocked), ['純愛'])
    await page.locator('summary').last().click()
    await click('导出')
    assert.deepEqual(await page.evaluate(() => Object.keys(window.file)), ['format', 'version', 'tags', 'blocked'])
    await page.evaluate(() => {
      window.file.blocked = Array.from({ length: 10 }, (_, i) => '标签' + i)
    })
    await click('合并导入')
    assert.equal(await page.getByText('确认导入').isDisabled(), true)
    await page.locator('details').last().locator('input').first().uncheck()
    await click('确认导入')
    await click('⊘ 长期屏蔽')
    await search.fill('新标签')
    await click('添加')
    assert.equal(await page.evaluate(() => window.api.library.value.blocked.length), 10)
    await page.getByLabel('关键词').fill('旅行')
    assert.equal(await page.getByText('开始搜索').isDisabled(), true)
    await page.getByLabel('本次搜索忽略长期屏蔽').check()
    await click('开始搜索')
    assert.deepEqual(await page.evaluate(() => window.last), ['旅行', true])
    await page.evaluate(() => {
      window.file.blocked = []
      window.file.tags = ['替换']
    })
    await click('覆盖导入')
    await click('确认导入')
    assert.equal(await page.evaluate(() => window.api.library.value.blocked.length), 10)
    await click('确定覆盖，无法撤销')
    assert.deepEqual(await page.evaluate(() => window.api.library.value.tags), ['替换'])
    await page.evaluate(() => {
      window.file.blocked = ['导入屏蔽']
      window.file.tags = ['合并']
    })
    await page.getByLabel('仅导入标签库').check()
    await click('合并导入')
    await click('确认导入')
    assert.deepEqual(await page.evaluate(() => window.api.library.value.blocked), [])
    await click('合并导入')
    await page.evaluate(() => window.api.discover(['预览后发现']))
    await click('确认导入')
    await page.getByText('本地标签已变化，请重新预览').waitFor()
    assert.deepEqual(
      await page.evaluate(() => {
        const { library, discover, planSearch } = window.api
        const before = library.value
        const original = Storage.prototype.setItem
        Storage.prototype.setItem = () => {
          throw new Error('QuotaExceededError')
        }
        try {
          discover(['未写入'])
        } finally {
          Storage.prototype.setItem = original
        }
        return [
          before === library.value,
          !!planSearch('校园', ['校園']).error,
          planSearch('旅行 -校园', ['校園']).query,
        ]
      }),
      [true, true, '旅行 -校园'],
    )
    await page.evaluate(() => localStorage.setItem('search.tagLibrary.v1', '{'))
    await mount()
    assert.equal(await page.evaluate(() => window.api.damaged.value), true)
    assert.equal(await page.getByText('开始搜索').isDisabled(), true)
    console.log(mode, 'advanced search isolated smoke OK')
    await page.close()
  }
} finally {
  await browser.close()
}
