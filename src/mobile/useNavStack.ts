import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { Ref } from 'vue'
import { invoke, isTauri } from '@tauri-apps/api/core'
import type { Comic, NovelMeta } from '../bindings.ts'
import { resetSearchMode, searchIsActive } from './searchMode.ts'
import { exitSelection, selectionActive } from './selectionMode.ts'

/// 菜单只列根屏；评论 / 详情 / 设置都是 push 进来的层级页
/// 详情用一个屏：目标是漫画还是小说由 ScreenTarget 决定，外壳据此选渲染哪个详情
export type MobileScreen =
  | 'discover'
  | 'search'
  | 'favorite'
  | 'ranking'
  | 'novel'
  | 'ai'
  | 'local'
  | 'history'
  | 'comments'
  | 'settings'
  | 'tasks'
  | 'detail'
  | 'authorWorks'

export interface DetailTarget {
  comicId: number
  title: string
  /// 本地库存等已经握有完整详情时直接带上，详情页无需先请求服务器
  comic?: Comic
  /// 从任务画廊打开同一本书时，仍要保留中间的画廊层。
  fromGallery?: boolean
}

export interface NovelTarget {
  novel: NovelMeta
}

export interface SearchTarget {
  keyword: string
}

export interface AuthorTarget { authorName: string }
export type ScreenTarget = DetailTarget | NovelTarget | SearchTarget | AuthorTarget

export function isAuthorTarget(target?: ScreenTarget): target is AuthorTarget {
  return !!target && 'authorName' in target
}

// Only consult a root tab after all sheets and pushed screens have been dismissed.
const rootBack = new Map<MobileScreen, () => boolean>()
export function useRootBack(screen: MobileScreen, handle: () => boolean) {
  rootBack.set(screen, handle)
  onBeforeUnmount(() => { if (rootBack.get(screen) === handle) rootBack.delete(screen) })
}

export function isNovelTarget(target: ScreenTarget | undefined): target is NovelTarget {
  return target !== undefined && 'novel' in target
}

export function isSearchTarget(target: ScreenTarget | undefined): target is SearchTarget {
  return target !== undefined && 'keyword' in target
}

export interface NavEntry {
  screen: MobileScreen
  target?: ScreenTarget
}

const EXIT_HINT_MS = 2000

// ---------- 浮层层栈（纯内存） ----------
interface OverlayLayer {
  close: () => void
  canGoBack?: () => boolean
}

const overlayLayers: OverlayLayer[] = []
export const hasOverlay = () => overlayLayers.length > 0

function openOverlayLayer(close: () => void, canGoBack?: () => boolean) {
  overlayLayers.push({ close, canGoBack })
}

function closeTopOverlay(after?: () => void) {
  const layer = overlayLayers.pop()
  if (layer === undefined) {
    after?.()
    return
  }
  layer.close()
  after?.()
}

export function useOverlayLayer(showing: Ref<boolean>, canGoBack?: () => boolean) {
  let attached = false

  watch(
    showing,
    (value) => {
      if (value) {
        if (!attached) {
          attached = true
          openOverlayLayer(() => {
            attached = false
            showing.value = false
          }, canGoBack)
        }
        return
      }
      if (!attached) {
        return
      }
      attached = false
      closeTopOverlay()
    },
    { flush: 'sync' },
  )

  onBeforeUnmount(() => {
    if (!attached) {
      return
    }
    attached = false
    closeTopOverlay()
  })
}

export function useNavStack(root: MobileScreen = 'search') {
  const stack = ref<NavEntry[]>([{ screen: root }])
  const exitHintVisible = ref(false)

  const current = computed(() => stack.value[stack.value.length - 1].screen)
  const currentTarget = computed(() => stack.value[stack.value.length - 1].target)
  const currentDetail = computed(() => {
    const target = currentTarget.value
    return target !== undefined && !isNovelTarget(target) && !isSearchTarget(target) && !isAuthorTarget(target) ? target : undefined
  })
  const canPop = computed(() => stack.value.length > 1)

  let exitTimer: ReturnType<typeof setTimeout> | undefined

  function clearExitHint() {
    exitHintVisible.value = false
    if (exitTimer !== undefined) {
      clearTimeout(exitTimer)
      exitTimer = undefined
    }
  }

  function push(screen: MobileScreen, target?: ScreenTarget) {
    clearExitHint()
    // 同一本漫画已在栈里：直接退到原来那层，不重复压栈
    if (screen === 'detail' && target !== undefined && !isNovelTarget(target) && !isSearchTarget(target) && !isAuthorTarget(target) && !target.fromGallery) {
      const index = stack.value.findIndex(
        (entry) =>
          entry.screen === 'detail' &&
          entry.target !== undefined &&
          !isNovelTarget(entry.target) &&
          !isSearchTarget(entry.target) &&
          !isAuthorTarget(entry.target) &&
          entry.target.comicId === target.comicId,
      )
      if (index >= 0) {
        stack.value = stack.value.slice(0, index + 1)
        return
      }
    }
    stack.value = [...stack.value, { screen, target }]
  }

  function replace(screen: MobileScreen) {
    clearExitHint()
    stack.value = [{ screen }]
  }

  function pop() {
    handleBack()
  }

  function pushOverlay(close: () => void) {
    openOverlayLayer(close)
  }

  function closeOverlay(after?: () => void) {
    closeTopOverlay(after)
  }

  async function exitApp() {
    clearExitHint()
    if (!isTauri()) return
    try {
      await invoke('exit_app')
    } catch (error) {
      console.error('退出应用失败', error)
    }
  }

  /// 唯一的返回入口：Android 原生通过 window.__jmBack() 调进来
  function handleBack() {
    if (overlayLayers.length > 0) {
      clearExitHint()
      // A pending write may prevent the sheet from closing. Keep its back handler attached.
      if (overlayLayers[overlayLayers.length - 1].canGoBack?.() === false) return
      closeTopOverlay()
      return
    }
    if (selectionActive(current.value)) {
      clearExitHint()
      exitSelection(current.value)
      return
    }
    if (stack.value.length > 1) {
      clearExitHint()
      stack.value = stack.value.slice(0, -1)
      return
    }
    if (rootBack.get(current.value)?.()) {
      clearExitHint()
      return
    }
    if (current.value !== root) {
      clearExitHint()
      replace(root)
      return
    }
    if (searchIsActive()) {
      clearExitHint()
      resetSearchMode()
      return
    }
    if (exitHintVisible.value) {
      void exitApp()
      return
    }
    clearExitHint()
    exitHintVisible.value = true
    exitTimer = setTimeout(() => {
      exitHintVisible.value = false
      exitTimer = undefined
    }, EXIT_HINT_MS)
  }

  onMounted(() => {
    ;(window as Window & { __jmBack?: () => boolean }).__jmBack = () => {
      handleBack()
      return true
    }
  })

  onBeforeUnmount(() => {
    delete (window as Window & { __jmBack?: () => boolean }).__jmBack
    clearExitHint()
  })

  return {
    stack,
    current,
    currentTarget,
    currentDetail,
    canPop,
    exitHintVisible,
    push,
    replace,
    pop,
    pushOverlay,
    closeOverlay,
  }
}
