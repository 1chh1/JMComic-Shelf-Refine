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
    const entry = 'appearance-smoke'
    const result = await build({
      mode,
      configFile: false,
      publicDir: false,
      logLevel: 'error',
      plugins: [
        vue(),
        {
          name: entry,
          resolveId(id) {
            if (id === entry) return id
          },
          load(id) {
            if (id === entry)
              return `
            import { createApp, watchEffect } from 'vue'
            import Settings from '/src/shared/AppearanceSettings.vue'
            import * as api from '/src/shared/appearance.ts'
            ${mobile ? "import '/src/mobile/theme.ts'" : 'watchEffect(api.applyAppearance)'}
            window.api = api
            createApp(Settings,{mobile:${mobile}}).mount('#app')`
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
    page.setDefaultTimeout(2500)
    await page.route('**/*', (route) => route.fulfill({ contentType: 'text/html', body: '<div id="app"></div>' }))
    await page.goto('http://localhost/')
    async function mount() {
      await page.reload()
      await page.addStyleTag({ content: css })
      await page.addScriptTag({ content: js })
    }
    const state = () =>
      page.evaluate(() => {
        const root = document.documentElement.dataset
        return [root.shelfTheme, root.shelfEffect, root.shelfMotion]
      })
    const click = (name) => page.getByRole('button', { name }).click()
    await mount()
    assert.equal(await page.locator('.swatches button').count(), 8)
    assert.deepEqual(await state(), ['light', 'modern', 'on'])
    await click('晨雾白青')
    await click('午夜黑粉')
    await click('玻璃效果')
    await page.getByRole('checkbox').uncheck()
    await mount()
    assert.deepEqual(await state(), ['midnight', 'glass', 'off'])
    if (mobile) assert.equal(await page.locator('html.night').count(), 1)
    await page.evaluate(() => window.api.setDarkMode(false))
    assert.deepEqual(await state(), ['mist', 'glass', 'off'])
    await click('恢复默认外观')
    assert.deepEqual(await state(), ['light', 'classic', 'on'])
    for (const value of ['0', '1']) {
      await page.evaluate(
        ([key, v]) => {
          localStorage.clear()
          localStorage.setItem(key, v)
        },
        [mobile ? 'mobile.night' : 'view:desktopDarkMode', value],
      )
      await mount()
      assert.deepEqual(await state(), [value === '1' ? 'dark' : 'light', 'classic', 'on'])
    }
    await page.evaluate(() => localStorage.setItem(window.api.appearanceKey, '{'))
    await mount()
    assert.deepEqual(await state(), ['dark', 'classic', 'on'])
    await page.close()
    console.log(mode, 'appearance controls OK')
  }
} finally {
  await browser.close()
}
