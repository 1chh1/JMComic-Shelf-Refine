import { defineConfig, transformWithEsbuild } from 'vite'
import type { Plugin } from 'vite'
import vue from '@vitejs/plugin-vue'
import UnoCSS from 'unocss/vite'
import vueJsx from '@vitejs/plugin-vue-jsx'
import vueDevTools from 'vite-plugin-vue-devtools'

// @ts-expect-error process is a nodejs global
const env = process.env
const host = env.TAURI_DEV_HOST

/// 把相对本配置文件的目录转成 alias 需要的绝对路径；不引 @types/node，手动补回 Windows 盘符
function configDir(relative: string): string {
  const path = decodeURIComponent(new URL(relative, import.meta.url).pathname)
  return path.replace(/^\/([A-Za-z]:)/, '$1').replace(/\/$/, '')
}

/// <script setup lang="tsx"> 的脚本子请求（id 形如 `<file>.vue?vue&type=script&lang.tsx`）。
/// vueJsx 的 include 是 /\.[jt]sx$/，这个 id 正好以 `lang.tsx` 结尾，于是整块脚本被它
/// 当成独立 TSX 文件交给 babel（isTSX:true）解析：`PropType<() => void>` 这种带箭头函数
/// 的类型参数会被当成 JSX 标签，模块直接 500（详情页的章节面板就是这么挂的）。
function isVueTsxScript(id: string): boolean {
  const queryIndex = id.indexOf('?')
  if (queryIndex === -1) {
    return false
  }
  const query = new URLSearchParams(id.slice(queryIndex + 1))
  // vue 插件拼的是无值参数 lang.tsx（不是 lang=tsx），两种写法都要认，否则这个插件永远不生效
  return (
    query.has('vue') &&
    query.get('type') === 'script' &&
    (query.get('lang') === 'tsx' || query.has('lang.tsx'))
  )
}

/// 先用 esbuild 把这块脚本的类型去掉、保留 JSX：之后 vueJsx 只处理 JSX，不会再误解析类型参数。
/// 只作用于 .vue 的 tsx 脚本块，独立的 .tsx 文件（如 ChapterCheckbox.tsx）完全不受影响。
function vueTsxScriptPlugin(): Plugin {
  return {
    name: 'jmcomic:vue-tsx-script',
    enforce: 'pre',
    async transform(code, id) {
      if (!isVueTsxScript(id)) {
        return
      }
      return transformWithEsbuild(code, id, { loader: 'tsx', jsx: 'preserve' })
    },
  }
}

// https://vitejs.dev/config/
export default defineConfig(({ mode }) => {
  return {
    plugins: [mode === 'android' && mobilePalette(), vueTsxScriptPlugin(), vue(), UnoCSS(), vueJsx(), vueDevTools({ componentInspector: false })],

    build: { outDir: mode === 'android' ? 'dist-android' : 'dist' },
    resolve: {
      alias: {
        '@shell': configDir(mode === 'android' ? 'src/mobile' : 'src/desktop'),
      },
    },

    // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
    //
    // 1. prevent vite from obscuring rust errors
    clearScreen: false,
    // 2. tauri expects a fixed port, fail if that port is not available
    server: {
      port: 5005,
      strictPort: true,
      host: host || false,
      hmr: host
        ? {
            protocol: 'ws',
            host,
            port: 1421,
          }
        : undefined,
      watch: {
        // 3. tell vite to ignore watching `src-tauri`
        ignored: ['**/src-tauri/**'],
      },
    },
  }
})

// Map legacy mobile style literals to theme tokens at build time. Keep image overlays,
// independent reader palettes, desktop styles and third-party components untouched.
function mobilePalette(): Plugin {
  return {
    name: 'refine:mobile-palette',
    enforce: 'pre',
    transform(css, id) {
      if (!id.includes('/src/mobile/') || !(id.endsWith('.css') || id.includes('type=style')) ||
          /Mobile(Novel|Comic)Reader\.vue/.test(id)) return
      return css.replace(/(\b(?:background(?:-color)?|color|border(?:-[a-z]+)?)\s*:\s*(?:[\d.]+px solid )?)(#[\da-f]{3}(?:[\da-f]{3})?|white|black)(?=\s*[;!}])/gi,
        (original, prefix: string, value: string) => {
          const hex = value === 'white' ? 'fff' : value === 'black' ? '000' : value.slice(1)
          const rgb = hex.length === 3 ? hex.split('').map(x=>x+x).join('') : hex
          const [r,g,b] = [0,2,4].map(i=>parseInt(rgb.slice(i,i+2),16)) as [number,number,number]
          const light = r*.3+g*.6+b*.1
          const accent = Math.max(r,g,b)-Math.min(r,g,b)>32
          let token = ''
          if (prefix.startsWith('border')) token = light>150 ? 'line' : ''
          else if (prefix.startsWith('background')) {
            if (light>200) token = accent ? 'tint' : light>251 ? 'page' : 'panel'
          } else if (light<181) token = accent ? 'accent' : light<82 ? 'ink' : 'muted'
          return token ? prefix+'var(--m-'+token+', '+value+')' : original
        })
    },
  }
}
