<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref, watch } from 'vue'
import type { Component } from 'vue'
import { useMessage, useNotification } from 'naive-ui'
import { PhSparkle, PhFolderSimple, PhDownloadSimple, PhGift, PhLightning } from '@phosphor-icons/vue'
import {listen} from '@tauri-apps/api/event'
import {refreshLibrary} from './library'
import { isTauri } from '@tauri-apps/api/core'
import LoginDialog from './components/AccountLogin.vue'
import { changeAccount, epoch, switching, expired, restoring, authAttempt } from './accounts'
import MobileNovelReader from './MobileNovelReader.vue'
import LoadingSpinner from '../components/LoadingSpinner.vue'
import { commands } from '../bindings.ts'
import type { Config, SignStatus } from '../bindings.ts'
import { showError, setErrorNotifier } from '../errors.ts'
import { listenLogErrors } from '../logNotifications.ts'
import { setLocale, useI18n } from '../i18n.ts'
import { useStore } from '../store.ts'
import { useNotifications } from '../notifications/useNotifications.ts'
import { PhCompass, PhBooks, PhUser, PhCaretLeft, PhMagnifyingGlass } from '@phosphor-icons/vue'
import './refine.css'
import { useSwipeDismiss } from './useSwipeDismiss.ts'
import LinePanel from './components/LinePanel.vue'
import ScreenPage from './components/ScreenPage.vue'
import MobileComicReader from './MobileComicReader.vue'
import DetailScreen from './screens/DetailScreen.vue'
import SearchScreen from './screens/SearchScreen.vue'
import NovelDetailScreen from './screens/NovelDetailScreen.vue'
import TasksScreen from './screens/TasksScreen.vue'
import HistoryScreen from './screens/HistoryScreen.vue'
import NovelScreen from './screens/NovelScreen.vue'
import RankingScreen from './screens/RankingScreen.vue'
import { isAuthorTarget, isNovelTarget, isSearchTarget, useOverlayLayer, useNavStack } from './useNavStack.ts'
import FollowingScreen from './screens/FollowingScreen.vue'
import type { NavEntry, ScreenTarget, MobileScreen } from './useNavStack.ts'
import { retryResult } from './netRetry.ts'
import { useTaskProgress } from './useTaskProgress.ts'
import { refreshFavoriteFolders } from '../favoriteFolders.ts'
import { SHELL_SCREENS, SHELL_SCREEN_COMPONENTS, isShellScreen } from './shellScreens.ts'
import { provideRootSwipe } from './usePagerSwipe.ts'

useSwipeDismiss()

const store = useStore()
const { t } = useI18n()
const message = useMessage()
const unlistenAttempt=listen<number>('mobile-auth-attempt',({payload})=>{
  if(authAttempt.value) authAttempt.value=payload
})
onBeforeUnmount(()=>void unlistenAttempt.then(fn=>fn()))
const unlistenAuth=listen<string>('mobile-auth-expired',({payload})=>{
  if(payload!==store.userProfile?.uid||expired.value)return
  expired.value=true
  message.warning('登录可能已失效，请在「我的」刷新数量核实或重新添加账号')
})
onBeforeUnmount(()=>void unlistenAuth.then(fn=>fn()))
const unlistenLibrary=listen('mobile-library-failed',()=>message.warning('在线收藏已变更，但本机总览写入失败，请核对档案'))
onBeforeUnmount(()=>void unlistenLibrary.then(fn=>fn()))
watch(()=>store.favoriteChange,()=>void refreshLibrary())
setErrorNotifier(useNotification())
if (isTauri()) {
  listenLogErrors()
}

const { current, currentTarget, exitHintVisible, stack, push, replace, pop, pushOverlay, closeOverlay } =
  useNavStack('discover')

/// 详情屏按目标类型二选一：小说目标渲染小说详情，其余渲染漫画详情
const novelTarget = computed(() => {
  const target = currentTarget.value
  return isNovelTarget(target) ? target.novel : undefined
})

/// 根屏顺序来自 SHELL_SCREENS，仅点击导航时移动轨道。
const activeIndex = ref(0)
/// 已经打开过的屏（访问过就保留，返回时数据/位置都还在）
const visitedScreens = ref<Set<string>>(new Set([SHELL_SCREENS[0]]))

const PUSHED_VIEWS: Partial<Record<MobileScreen, Component>> = {
  history: HistoryScreen,
  novel: NovelScreen,
  ranking: RankingScreen,
  search: SearchScreen,
}
interface PushedLayer {
  key: number
  view: Component
  props: Record<string, unknown>
}
function layerFromEntry(entry: NavEntry, index: number): PushedLayer | undefined {
  if (entry.screen === 'authorWorks' && isAuthorTarget(entry.target)) {
    return { key: index, view: FollowingScreen, props: { author: entry.target.authorName, active: index === stack.value.length - 2 } }
  }
  if (entry.screen === 'detail') {
    if (isNovelTarget(entry.target)) {
      return { key: index, view: NovelDetailScreen, props: { novel: entry.target.novel } }
    }
    if (isSearchTarget(entry.target) || isAuthorTarget(entry.target) || entry.target === undefined) {
      return { key: index, view: DetailScreen, props: { detail: undefined } }
    }
    return { key: index, view: DetailScreen, props: { detail: entry.target } }
  }
  if (entry.screen === 'novel' && isSearchTarget(entry.target)) {
    return { key: index, view: NovelScreen, props: { initialKeyword: entry.target.keyword } }
  }
  if (entry.screen === 'search') {
    const keyword = isSearchTarget(entry.target) ? entry.target.keyword : undefined
    return { key: index, view: SearchScreen, props: keyword === undefined ? {} : { initialKeyword: keyword } }
  }
  if (entry.screen === 'tasks') {
    return { key: index, view: TasksScreen, props: { active: index === stack.value.length - 2 } }
  }
  const view = PUSHED_VIEWS[entry.screen]
  return view === undefined ? undefined : { key: index, view, props: {} }
}
const pushedLayers = computed<PushedLayer[]>(() =>
  stack.value
    .slice(1)
    .map((entry, index) => layerFromEntry(entry, index))
    .filter((layer): layer is PushedLayer => layer !== undefined),
)
const hasPushed = computed(() => pushedLayers.value.length > 0)

function onPushedSearch(keyword: string) {
  if (novelTarget.value !== undefined) {
    searchNovelTag(keyword)
    return
  }
  searchComicTag(keyword)
}

/// 仅挂载已访问的根屏。
const mountedScreens = visitedScreens

function switchTo(screen: MobileScreen) {
  if (!isShellScreen(screen)) {
    return
  }
  if (!visitedScreens.value.has(screen)) {
    visitedScreens.value = new Set([...visitedScreens.value, screen])
  }
  if (screen !== current.value || hasPushed.value) {
    replace(screen)
  }
}

provideRootSwipe(screen => !hasPushed.value && current.value === screen && !barPanel.value &&
  !store.readerTarget && !store.novelReaderTarget)

const trackStyle = computed(() => ({
  transform: `translate3d(${-activeIndex.value * 100}%, 0, 0)`,
  transition: `transform 280ms cubic-bezier(0.22, 0.8, 0.36, 1)`,
}))

watch(
  current,
  (screen) => {
    // 只有栈底根屏才驱动根屏分页器；压入的搜索页也会叫 search，
    // 不能让它把底下的根屏滚到搜索页
    if (stack.value.length !== 1 || !isShellScreen(screen)) {
      return
    }
    activeIndex.value = SHELL_SCREENS.indexOf(screen)
    if (!visitedScreens.value.has(screen)) {
      visitedScreens.value = new Set([...visitedScreens.value, screen])
    }
  },
  { immediate: true },
)

const loginDialogShowing = ref(false)
useOverlayLayer(loginDialogShowing)
// Keep the IME's Enter from activating the button that regains focus after login.
watch(loginDialogShowing,(open,_,cleanup)=>{
  if(!open)return
  const enter=(event:KeyboardEvent)=>{
    if(event.key==='Enter' && event.target instanceof HTMLInputElement && event.target.closest('.n-dialog')){
      if(event.isComposing)event.stopPropagation()
      else event.preventDefault()
    }
  }
  document.addEventListener('keydown',enter,true)
  cleanup(()=>document.removeEventListener('keydown',enter,true))
},{flush:'sync'})
watch(epoch,()=>{
  closeBarPanel()
  stack.value=stack.value.slice(0,1)
  visitedScreens.value=new Set([SHELL_SCREENS[activeIndex.value]])
})
// 顶栏角标与任务页共用同一份下载 / 导出任务进度
const { activeCount: activeTaskCount } = useTaskProgress()
const { notification, refreshNotifications } = useNotifications()
/// 登录后刷新通知与收藏夹缓存
watch(
  () => store.userProfile,
  (profile) => {
    notification.value=undefined
    void refreshNotifications()
    if (profile !== undefined) {
      void refreshFavoriteFolders(true)
    }
  },
  { immediate: true },
)
// 打开设置页时刷新一次通知（账号分组里要显示官方最新一条）
watch(
  () => current.value === 'settings',
  (showing) => {
    if (showing) void refreshNotifications()
  },
)

/// 每日签到：未登录不显示入口；状态未查到（undefined）时也不占位置
const signedToday = ref<boolean>()
const signStatus = ref<SignStatus>()
const signingIn = ref(false)
/// 顶栏入口的连点窗口：200ms 内的重复点按只认第一次，快速连点压不出两层。
/// 按入口分别计时：先点历史再点下载不该被当成连点吞掉
const BAR_TAP_GUARD_MS = 200
const lastBarTapAt = new Map<string, number>()
function barTapAllowed(key: string) {
  const now = performance.now()
  if (now - (lastBarTapAt.get(key) ?? 0) < BAR_TAP_GUARD_MS) {
    return false
  }
  lastBarTapAt.set(key, now)
  return true
}

/// 签到 / 线路是浮层面板：同一时刻只开一个，再点同一个按钮就关掉
type BarPanel = 'sign' | 'line'
const barPanel = ref<BarPanel>()
const signPanelOpen = computed(() => barPanel.value === 'sign')
const panelVisible = computed({get:()=>!!barPanel.value,set:(v:boolean)=>{if(!v)closeBarPanel()}})
useOverlayLayer(panelVisible)
const linePanelOpen = computed(() => barPanel.value === 'line')
const tasksOpen = computed(() => current.value === 'tasks')

function closeBarPanel() {
  barPanel.value = undefined
}

function toggleBarPanel(panel: BarPanel) {
  if (barPanel.value === panel) {
    closeBarPanel()
    return
  }
  barPanel.value = panel
  // 开浮层时收掉任务页：同一时刻只留一个窗体
  if (current.value === 'tasks') {
    pop()
  }
}

/// 历史 / 任务两个压栈入口共用：已在目标页就什么都不做；
/// 两个顶栏页之间来回点时只把当前这一层换掉，不往上叠新层
function goBarScreen(screen: 'history' | 'tasks') {
  if (current.value === screen) {
    return
  }
  if (stack.value.length>1 && (current.value === 'history' || current.value === 'tasks')) {
    stack.value = [...stack.value.slice(0, -1), { screen }]
    return
  }
  if (stack.value.some((entry) => entry.screen === screen)) {
    return
  }
  push(screen)
}



/// 顶栏下载入口：任务页可开可关，关闭只退回自己这一层
function toggleTasks() {
  if (!barTapAllowed('tasks')) {
    return
  }
  closeBarPanel()
  if (current.value === 'tasks') {
    pop()
    return
  }
  goBarScreen('tasks')
}

async function refreshSignStatus() {
  if (store.userProfile === undefined) {
    signedToday.value = undefined
    signStatus.value = undefined
    if (barPanel.value === 'sign') {
      barPanel.value = undefined
    }
    return
  }

  signedToday.value=undefined
  signStatus.value=undefined
  const started=epoch.value
  const result = await retryResult(() => commands.getSignStatus())
  if(started!==epoch.value)return
  if (result.status === 'error') {
    signedToday.value = false
    showError(result.error)
    return
  }
  signStatus.value = result.data
  signedToday.value = result.data.signed_today === true
}

watch(() => store.userProfile, () => void refreshSignStatus(), { immediate: true })

/// 连续/累计天数：接口没给现成字段，就用 record 里的日期算（没有记录就不显示）
const signDays = computed(() => {
  const record = signStatus.value?.record
  if (record === undefined || record.length === 0) {
    return undefined
  }
  const signedDates = new Set<number>()
  for (const week of record) {
    for (const day of week) {
      if (day.signed === true) {
        signedDates.add(Number(day.date))
      }
    }
  }
  if (signedDates.size === 0) {
    return { streak: 0, total: 0 }
  }
  const today = new Date().getDate()
  let streak = 0
  let cursor = signedDates.has(today) ? today : today - 1
  while (signedDates.has(cursor)) {
    streak += 1
    cursor -= 1
  }
  return { streak, total: signedDates.size }
})

async function signInNow() {
  if (signingIn.value) {
    return
  }
  signingIn.value = true
  try {
    const started=epoch.value
    const result = await commands.signIn()
    if(started!==epoch.value)return
    if (result.status === 'error') {
      showError(result.error)
      return
    }

    signedToday.value = true
    message.success(
      result.data.already_signed === true ? t('sign.alreadySigned') : (result.data.msg ?? t('sign.success')),
    )
    // 重新取一次状态，把 record / 天数一起更新；若接口还读到缓存也不能把刚签成功改回去
    await refreshSignStatus()
    if(started!==epoch.value)return
    signedToday.value = true
    if (signStatus.value !== undefined) {
      signStatus.value = { ...signStatus.value, signed_today: true }
    }
    window.setTimeout(() => {
      if (started===epoch.value && barPanel.value === 'sign') {
        barPanel.value = undefined
      }
    }, 700)
  } finally {
    signingIn.value = false
  }
}

/// 阅读器浮层：详情里点章节、或之后任何入口设了 store.readerTarget 都会开
const readerShowing = ref(false)

watch(
  () => store.readerTarget,
  (target) => {
    if (target !== undefined) readerShowing.value = true
  },
)
// 阅读器打开时压一层历史：返回键先关阅读器，再回到详情
watch(readerShowing, (value) => {
  if (value) {
    pushOverlay(() => {
      readerShowing.value = false
    })
    return
  }
  store.readerTarget = undefined
  closeOverlay()
})

/// 小说阅读器浮层：详情页点章节后由 store.novelReaderTarget 触发
const novelReaderShowing = ref(false)
watch(
  () => store.novelReaderTarget,
  (target) => {
    if (target !== undefined) novelReaderShowing.value = true
  },
)
watch(novelReaderShowing, (value) => {
  if (value) {
    pushOverlay(() => {
      novelReaderShowing.value = false
    })
    return
  }
  store.novelReaderTarget = undefined
  closeOverlay()
})

/// 浏览器预览没有 Tauri 后端：给一份能渲染外壳的默认配置，真实运行永远走后端
function previewConfig(): Config {
  return {
    username: '',
    password: '',
    autoLogin: false,
    blockedTags: [],
    manualBlockedTags: [],
    downloadDir: '',
    exportDir: '',
    downloadFormat: 'Jpeg',
    dirFmt: '{comicTitle}/{chapterTitle}',
    proxyMode: 'NoProxy',
    proxyHost: '',
    proxyPort: 0,
    enableFileLogger: false,
    chapterConcurrency: 1,
    chapterDownloadIntervalSec: 0,
    imgConcurrency: 1,
    imgDownloadIntervalSec: 0,
    downloadAllFavoritesIntervalSec: 0,
    updateDownloadedComicsIntervalSec: 0,
    apiDomainMode: 'Domain1',
    customApiDomain: '',
    shouldDownloadCover: true,
    splitReader: false,
    windowWidth: 400,
    windowHeight: 800,
    createPdfConcurrency: 1,
    enableMergePdf: false,
    exportSkipMode: 'None',
    language: 'zh-CN',
  }
}

let saveTimer: number | undefined
let lastSavedConfig = ''

async function saveConfigNow() {
  saveTimer = undefined
  if (store.config === undefined) return

  const json = JSON.stringify(store.config)
  if (json === lastSavedConfig) return
  lastSavedConfig = json

  if (!isTauri()) return
  const result = await commands.saveConfig(store.config)
  if (result.status === 'error') {
    lastSavedConfig = ''
    showError(result.error)
    return
  }
  if (current.value === 'settings') {
    message.success(t('app.saveConfigSuccess'))
  }
}

watch(
  () => store.config,
  () => {
    if (store.config === undefined) return
    if (saveTimer !== undefined) window.clearTimeout(saveTimer)
    saveTimer = window.setTimeout(() => void saveConfigNow(), 400)
  },
  { deep: true },
)

const bootFailed = ref(false)
function retryBoot(){ location.reload() }
onMounted(async () => {
  try {
    store.config = await commands.getConfig()
  } catch (error) {
    console.error(error)
    if (isTauri()) { bootFailed.value = true; return }
    store.config = previewConfig()
  }
  lastSavedConfig = JSON.stringify(store.config)
  setLocale(store.config.language)

  if (isTauri()) {
    try { await changeAccount({kind:'restore'}) }
    catch(e) { message.warning(String(e)) }
  }
})

function navigate(screen: MobileScreen, target?: ScreenTarget) {
  if(isShellScreen(screen)){switchTo(screen);return}
  push(screen, target)
}

/// 详情里点标签：填进搜索框后回到搜索根屏，由搜索屏自己发起搜索
function searchComicTag(keyword: string) {
  const searchIndex = stack.value.findIndex((entry) => entry.screen === 'search')
  if (searchIndex > 0) {
    stack.value = [...stack.value.slice(0, searchIndex), { screen: 'search', target: { keyword } }]
    return
  }
  if (searchIndex === 0) {
    store.pendingSearch = keyword
    stack.value = stack.value.slice(0, 1)
    return
  }
  push('search', { keyword })
}

/// 小说详情里点标签：压一层小说屏，由它接住关键词搜小说
function searchNovelTag(keyword: string) {
  navigate('novel', { keyword })
}

/// Root navigation stays independent of pushed detail and reader layers.
const roots = [PhCompass,PhBooks,PhSparkle, PhFolderSimple,PhUser]
const labels = ['发现','书架','AI 搜索','本地','我的']
const pages:Partial<Record<MobileScreen,string>>={search:'搜索',detail:'作品详情',novel:'小说',tasks:'任务',ranking:'排行榜',history:'历史',authorWorks:'作者作品'}
</script>

<template>
  <div v-if="store.config === undefined" class="loading">
    <button v-if="bootFailed" @click="retryBoot">读取设置失败，点击重试</button><template v-else><loading-spinner :size="16" /><span>{{ t('mobile.loading') }}</span></template>
  </div>

  <div v-else class="shell" :class="{ reading: store.readerTarget || store.novelReaderTarget }" :inert="switching && !restoring">
    <div v-if="switching && !restoring" role="status" class="auth-status">正在核实账号…{{authAttempt ? '（'+authAttempt+'/3）' : ''}}</div>
    <!-- 线路面板的遮罩：压在内容上、顶栏之下，点空白处关面板但顶栏按钮照常可点 -->
    <div v-if="linePanelOpen" class="panel-scrim" @click="closeBarPanel()" />

    <!-- 全站一条顶栏：根屏 / 评论 / 设置 / 任务 / 详情完全一样，返回交给系统返回键 -->
    <header class="top-bar">
      <button v-if="hasPushed" class="icon-button" aria-label="返回" @click="pop"><PhCaretLeft :size="23"/></button>
      <strong class="root-heading">{{ hasPushed ? pages[current] : labels[activeIndex] }}</strong>
      <div class="bar-actions">
        <button v-if="!hasPushed" class="icon-button" aria-label="搜索" @click="navigate('search')"><PhMagnifyingGlass :size="23"/></button>
        <!-- 顺序固定：签到 · 历史 · 下载 · 线路；签到/下载/线路是可开可关的窗体，历史是跳页 -->
        <button
          v-if="signedToday !== undefined"
          class="icon-button sign-button"
          :class="signedToday ? 'signed' : 'unsigned'"
          type="button"
          :aria-label="signedToday ? t('mobile.signedTodayButton') : t('sign.button')"
          :title="signedToday ? t('mobile.signedTodayButton') : t('sign.button')"
          @click="toggleBarPanel('sign')">
          <ph-gift :size="20" />
          <span v-if="signedToday === false" class="sign-dot" />
        </button>

        <span class="task-wrap">
          <button
            class="icon-button"
            :class="{ 'is-open': tasksOpen }"
            type="button"
            :aria-label="t('mobile.tasksTitle')"
            :title="t('mobile.tasksTitle')"
            :aria-expanded="tasksOpen"
            @click="toggleTasks()">
            <ph-download-simple :size="21" />
          </button>
          <span v-if="activeTaskCount > 0" class="task-badge">
            {{ activeTaskCount > 99 ? '99+' : activeTaskCount }}
          </span>
        </span>
        <button
          class="icon-button"
          :class="{ 'is-open': linePanelOpen }"
          type="button"
          :aria-label="t('mobile.lineButton')"
          :title="t('mobile.lineButton')"
          :aria-expanded="linePanelOpen"
          @click="toggleBarPanel('line')">
          <ph-lightning :size="21" />
        </button>
      </div>

      <button class="profile-dot" aria-label="账号" @click="store.userProfile ? switchTo('settings') : loginDialogShowing=true">{{store.userProfile?.username.slice(0,1) || '登录'}}</button>
      <!-- 线路面板：从顶栏向下弹出，再点线路按钮或点面板外都能关 -->
      <line-panel v-if="linePanelOpen" @close="closeBarPanel()" />
    </header>

    <main class="screen-host">
      <!-- 5 屏横向分页：顺序来自 SHELL_SCREENS，跟手位移 + 松手切换 -->
      <div class="pager">
        <div class="track" :style="trackStyle">
          <!-- 屏按 flex 顺序并排，位移只由轨道负责，别在屏上再加一次 -->
          <div v-for="(screen,index) in SHELL_SCREENS" :key="epoch+screen" class="slide" :inert="hasPushed || index!==activeIndex">
            <screen-page
              v-if="mountedScreens.has(screen)"
              :view="SHELL_SCREEN_COMPONENTS[screen]"
              :view-props="['local','favorite','discover'].includes(screen) ? { active: current === screen } : undefined"
              @navigate="navigate"
              @login="loginDialogShowing = true" />
          </div>
        </div>
      </div>

      <!-- 详情 / 任务 / 历史 / 小说 / 排行榜压在上面：下面的分页器不卸载，返回就是原样 -->
      <div v-if="pushedLayers.length > 0" class="pushed-stack">
        <div
          v-for="(layer, index) in pushedLayers"
          :key="layer.key"
          v-show="index === pushedLayers.length - 1"
          class="pushed">
          <screen-page
            :view="layer.view"
            :view-props="layer.props"
            @navigate="navigate"
            @search="onPushedSearch" />
        </div>
      </div>
    </main>

    <nav v-if="!hasPushed" class="bottom-nav"><button v-for="(item,i) in SHELL_SCREENS" :key="item" :aria-current="current===item?'page':undefined" :class="{chosen:current===item}" @click="switchTo(item)"><component :is="roots[i]" :size="25" :weight="current===item?'fill':'regular'"/>{{labels[i]}}</button></nav>

    <div v-if="exitHintVisible" class="exit-hint">{{ t('mobile.exitHint') }}</div>

    <div
      v-if="signPanelOpen"
      class="sign-overlay"
      @click.self="closeBarPanel()">
      <div class="sign-sheet" role="dialog" aria-modal="true">
        <div class="sign-head">
          <span class="sign-title">{{ t('mobile.signTitle') }}</span>
          <button class="sign-close" type="button" :aria-label="t('common.cancel')" @click="closeBarPanel()">
            ×
          </button>
        </div>
        <p class="sign-state">
          {{ signedToday ? t('mobile.signedToday') : t('mobile.notSignedToday') }}
        </p>
        <p v-if="signDays !== undefined" class="sign-days">
          {{ t('mobile.signDays', { streak: signDays.streak, total: signDays.total }) }}
        </p>
        <p v-if="signStatus?.event_name" class="sign-event">
          {{ signStatus.event_name }}
          <template v-if="signStatus.currentProgress"> · {{ signStatus.currentProgress }}</template>
        </p>
        <button
          class="sign-action"
          type="button"
          :disabled="signingIn || signedToday === true"
          @click="signInNow">
          {{
            signedToday
              ? t('mobile.signedTodayButton')
              : signingIn
                ? t('mobile.signingIn')
                : t('sign.button')
          }}
        </button>
      </div>
    </div>

    <login-dialog v-if="loginDialogShowing" v-model:showing="loginDialogShowing" />
    <mobile-comic-reader
      v-if="store.readerTarget !== undefined"
      v-model:showing="readerShowing"
      :comic="store.readerTarget?.comic"
      :comic-id="store.readerTarget?.comicId"
      :offline="store.readerTarget?.offline"
      :start-chapter="store.readerTarget?.chapterIndex" />
    <mobile-novel-reader
      v-if="store.novelReaderTarget !== undefined"
      v-model:showing="novelReaderShowing"
      :target="store.novelReaderTarget" />
  </div>
</template>

<style scoped>
.root-heading{font-size:23px;flex:1;letter-spacing:-.6px;padding-left:6px}
.profile-dot{background:var(--m-tint, #e1eef5);color:var(--m-accent, #24617b);border-radius:50%;border:0;width:36px;height:36px;font-size:12px;font-weight:700}
.bottom-nav{display:flex;border-top:1px solid var(--m-line, #edf0f3);background:var(--m-page, white);padding:7px 0 calc(7px + env(safe-area-inset-bottom));flex:none}
.bottom-nav button{display:grid;justify-items:center;gap:3px;flex:1;min-width:0;white-space:nowrap;padding:4px;border:none;background:none;color:var(--m-muted, #737987);font-size:12px}
.bottom-nav .chosen{color:var(--m-accent, #ed672b);font-weight:700}

.loading {
  position: fixed;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  background: var(--m-page, #fff);
  color: var(--m-accent, #ff7a00);
  font-size: 13px;
}

.shell {
  position: fixed;
  inset: 0;
  display: flex;
  flex-direction: column;
  background: var(--m-page, #fff);
  color: var(--m-ink, #1f1f1f);
}

.top-bar {
  position: relative;
  z-index: 10;
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  padding-top: calc(6px + env(safe-area-inset-top));
  border-bottom: 1px solid var(--m-line, #ececec);
  background: var(--m-page, #fff);
}

.user {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  padding: 2px 6px 2px 0;
  border: none;
  background: none;
  color: inherit;
}

.user-name {
  max-width: 116px;
  overflow: hidden;
  font-size: 14px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bar-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}

.task-wrap {
  position: relative;
  display: flex;
}

.icon-button {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 38px;
  height: 38px;
  border: none;
  border-radius: 50%;
  background: var(--m-panel, #f4f4f4);
  color: var(--m-ink, #444);
}

/* 开着的窗体按钮：和线路面板/签到面板的高亮呼应 */
.icon-button.is-open {
  background: var(--ui-tint, var(--m-panel, #fff2e6));
  color: var(--m-accent, #d96200);
}

/* 线路面板遮罩：压在内容上、顶栏之下，只负责「点外面关掉」 */
.panel-scrim {
  position: fixed;
  inset: 0;
  z-index: 9;
  background: transparent;
}

.sign-button {
  position: relative;
}

.sign-button.unsigned {
  background: var(--ui-tint, var(--m-panel, #fff2e6));
  color: var(--m-accent, #d96200);
}

.sign-button.signed {
  background: var(--m-panel, #f4f4f4);
  color: var(--m-muted, #aaa);
}

.sign-dot {
  position: absolute;
  top: 2px;
  right: 2px;
  width: 8px;
  height: 8px;
  border: 2px solid var(--m-line, #fff);
  border-radius: 50%;
  background: #f04438;
  box-sizing: content-box;
}

.sign-overlay {
  position: fixed;
  inset: 0;
  z-index: 80;
  display: flex;
  align-items: flex-end;
  background: rgb(0 0 0 / 32%);
}

.sign-sheet {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 100%;
  padding: 14px 16px calc(18px + env(safe-area-inset-bottom));
  border-radius: 16px 16px 0 0;
  background: var(--m-page, #fff);
  box-shadow: 0 -4px 18px rgb(0 0 0 / 12%);
}

.sign-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.sign-title {
  font-size: 16px;
  font-weight: 600;
}

.sign-close {
  width: 30px;
  height: 30px;
  border: none;
  border-radius: 50%;
  background: var(--m-panel, #f3f3f3);
  color: var(--m-muted, #666);
  font-size: 18px;
  line-height: 30px;
}

.sign-state {
  margin: 0;
  color: var(--m-ink, #333);
  font-size: 14px;
}

.sign-days,
.sign-event {
  margin: 0;
  color: var(--m-muted, #888);
  font-size: 12px;
}

.sign-action {
  margin-top: 6px;
  padding: 10px 0;
  border: none;
  border-radius: 999px;
  background: var(--ui-primary, #ff7a00);
  color: var(--ui-on-primary, #fff);
  font-size: 14px;
  font-weight: 600;
}

.sign-action:disabled {
  background: var(--m-panel, #f0f0f0);
  color: var(--m-muted, #999);
}

.task-badge {
  position: absolute;
  top: -1px;
  right: -1px;
  min-width: 18px;
  padding: 0 4px;
  border: 2px solid var(--m-line, #fff);
  border-radius: 999px;
  background: var(--ui-primary, #ff7a00);
  color: var(--ui-on-primary, #fff);
  font-size: 10px;
  font-weight: 600;
  line-height: 14px;
  text-align: center;
  box-sizing: content-box;
}

.screen-host {
  position: relative;
  flex: 1;
  overflow: hidden;
}

/* 横向分页：轨道自己位移，每屏各自滚动 */
.pager {
  position: absolute;
  inset: 0;
  overflow: hidden;
}

.track {
  display: flex;
  height: 100%;
}

.slide {
  flex: 0 0 100%;
  height: 100%;
  min-width: 0;
}

/* 详情 / 任务：盖住分页器，返回时下面原样保留 */
.pushed-stack {
  position: absolute;
  inset: 0;
  z-index: 2;
}

.pushed {
  position: absolute;
  inset: 0;
  background: var(--m-panel, #f5f5f6);
}

.exit-hint {
  position: fixed;
  left: 50%;
  bottom: calc(88px + env(safe-area-inset-bottom));
  padding: 8px 16px;
  border-radius: 999px;
  background: rgb(0 0 0 / 75%);
  color: #fff;
  font-size: 13px;
  pointer-events: none;
  transform: translateX(-50%);
  z-index: 60;
}
</style>
<style scoped>
.auth-status{position:fixed;top:60px;left:50%;transform:translateX(-50%);z-index:150;background:#392b24;color:white;padding:9px 16px;border-radius:18px;white-space:nowrap}
</style>
