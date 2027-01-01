<script setup lang="tsx">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { markAuthReady, setErrorNotifier, showError } from './errors.ts'
import { listenLogErrors } from './logNotifications.ts'
import { commands } from './bindings.ts'
import type { Config } from './bindings.ts'
import { useMessage, useNotification } from 'naive-ui'
import LoginDialog from './dialogs/LoginDialog.vue'
import AccountProfilesDialog from './dialogs/AccountProfilesDialog.vue'
import SearchPane from './panes/SearchPane.vue'
import DetailDrawer from './desktop/DetailDrawer.vue'
import DesktopShell from './desktop/DesktopShell.vue'
import ShellPage from './desktop/ShellPage.vue'
import FavoritePane from './panes/FavoritePane.vue'
import AiPane from './panes/AiPane.vue'
import FavoritesOverviewPane from './panes/FavoritesOverviewPane.vue'
import FollowingPane from './desktop/following/FollowingPane.vue'
import TemporaryPane from './panes/TemporaryPane.vue'
import GalleryPane from './panes/GalleryPane.vue'
import LocalClassificationPane from './panes/LocalClassificationPane.vue'
import LocalClassificationDialog from './dialogs/LocalClassificationDialog.vue'
import { classificationScope, switchClassificationAccount } from './localClassification.ts'
import AboutDialog from './dialogs/AboutDialog.vue'
import DownloadedPane from './panes/DownloadedPane/DownloadedPane.vue'
import { useStore } from './store.ts'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import RankingPane from './panes/RankingPane.vue'
import CommentsPane from './panes/CommentsPane.vue'
import WeeklySerialPane from './panes/WeeklySerialPane.vue'
import NovelPane from './panes/NovelPane.vue'
import ComicReader from './reader/ComicReader.vue'
import NovelReader from './reader/NovelReader.vue'
import CoverPreview from './components/CoverPreview.vue'
import SettingsDialog from './dialogs/SettingsDialog/SettingsDialog.vue'
import LoadingSpinner from './components/LoadingSpinner.vue'
import { useI18n } from './i18n.ts'
import { useNotifications } from './notifications/useNotifications.ts'
import { useBookmarkUpdates, refreshBookmarks } from './bookmarks.ts'
import ComicContextMenu from './components/ComicContextMenu.vue'
import { refreshFavoriteFolders } from './favoriteFolders.ts'

const store = useStore()
useBookmarkUpdates()
const showGlobalComments = false
const { t, locale, setLocale } = useI18n()

watch(
  () => store.userProfile?.uid,
  (uid) => switchClassificationAccount(uid ?? null),
  { immediate: true, flush: 'sync' },
)

const stopClassificationListener = listen<{ accountUid: string; comicIds: number[] }>(
  'local-classification-favorites-removed',
  ({ payload }) => {
    const scope = classificationScope.value
    if (scope.accountUid === payload.accountUid) scope.onFavoritesRemoved(payload.comicIds)
  },
).catch((error: unknown) => console.warn(error))
onBeforeUnmount(() => void stopClassificationListener.then((stop) => stop?.()))

const message = useMessage()
// 错误通知统一走右下角，实例在这里注册一次
setErrorNotifier(useNotification())
listenLogErrors()

const readerShowing = ref<boolean>(false)
/// 小说阅读浮层：与漫画阅读器并列，跟 store.novelReaderTarget 一起开关
const novelReaderShowing = ref<boolean>(false)
const loginDialogShowing = ref<boolean>(false)
const accountProfilesShowing = ref(false)

// 任何页面把 store.readerTarget 设上就会打开阅读器
watch(
  () => store.readerTarget,
  (target) => {
    if (target !== undefined) {
      readerShowing.value = true
    }
  },
)

// 阅读器自己关闭后清掉目标，组件随之卸载
watch(readerShowing, (value) => {
  if (!value) {
    store.readerTarget = undefined
  }
})

// 小说阅读浮层：和漫画一样的开关方式
watch(
  () => store.novelReaderTarget,
  (target) => {
    if (target !== undefined) {
      novelReaderShowing.value = true
    }
  },
)

watch(novelReaderShowing, (value) => {
  if (!value) {
    store.novelReaderTarget = undefined
  }
})
const aboutDialogShowing = ref<boolean>(false)
const settingsDialogShowing = ref<boolean>(false)
const settingsPanel = ref<InstanceType<typeof SettingsDialog>>()

const { hasUnreadNotification, refreshNotifications } = useNotifications()
/// 登录后刷新通知与收藏夹缓存
watch(
  () => store.userProfile,
  (profile) => {
    void refreshNotifications()
    if (profile !== undefined) {
      void refreshFavoriteFolders(true)
    }
  },
  { immediate: true },
)
/// 打开配置页时再刷新一次（不做常驻轮询）
watch(settingsDialogShowing, (showing) => {
  if (showing) {
    void refreshNotifications()
  }
})

// 配置保存：合并短时间内的连续修改（输入框是边打字边改的），避免每个按键都写一次盘
let saveTimer: number | undefined
// 上一次成功保存的内容，用来跳过"其实没变"的保存（比如刚启动把配置读进来那一次）
let lastSavedConfig = ''

async function saveConfigNow() {
  if (saveTimer !== undefined) window.clearTimeout(saveTimer)
  saveTimer = undefined
  if (store.config === undefined) {
    return true
  }

  const json = JSON.stringify(store.config)
  if (json === lastSavedConfig) {
    return true
  }
  lastSavedConfig = json

  const result = await commands.saveConfig(store.config)
  if (result.status === 'error') {
    // 保存失败（比如代理地址不合法）时把记录清掉，下次改动还会再试一次
    lastSavedConfig = ''
    showError(result.error)
    return false
  }

  // 只有"在配置弹窗里改"才提示保存成功：
  // 选导出目录、切本地库存来源这类操作不需要提示
  if (settingsDialogShowing.value) {
    message.success(t('app.saveConfigSuccess'))
  }
  return true
}

watch(
  () => store.config,
  () => {
    if (store.config === undefined) {
      return
    }
    if (saveTimer !== undefined) {
      window.clearTimeout(saveTimer)
    }
    saveTimer = window.setTimeout(() => void saveConfigNow(), 400)
  },
  { deep: true },
)

/// 主窗口尺寸记进配置：换网格档位时窗口会跟着缩放，下次启动也用这个尺寸
function rememberWindowSize() {
  if (store.config === undefined) {
    return
  }
  store.config.windowWidth = window.innerWidth
  store.config.windowHeight = window.innerHeight
}

/// 今天是否已签到：undefined = 未登录或还没查到（这两种情况都不显示签到按钮）
const signedToday = ref<boolean>()
const signingIn = ref<boolean>(false)

/// 查今天是否已签到。未登录不查：后端会先走 get_user_profile 校验，未登录必然报「登录态无效或已过期」
async function refreshSignStatus() {
  if (store.userProfile === undefined) {
    signedToday.value = undefined
    return
  }

  const uid = store.userProfile.uid
  const result = await commands.getSignStatus()
  if (uid !== store.userProfile?.uid) return false
  if (result.status === 'error') {
    // 查不到就放行按钮兜底：点下去若其实已签过，后端会回 already_signed，一样能收起来
    if (signedToday.value === undefined) signedToday.value = false
    showError(result.error)
    return false
  }
  signedToday.value = result.data.signed_today === true
}

// 登录（含启动时的自动登录、切换账号）后查一次，退出登录后状态复位、按钮随之消失
watch(() => store.userProfile, () => void refreshSignStatus(), { immediate: true })

/// 签到：成功后按钮立即消失；今天已经签过时后端也返回 Ok（already_signed），同样收起来
async function signInNow() {
  signingIn.value = true
  try {
    const result = await commands.signIn()
    if (result.status === 'error') {
      showError(result.error)
      return
    }

    signedToday.value = true
    if (result.data.already_signed === true) {
      message.success(t('sign.alreadySigned'))
      return
    }
    // 优先用官方返回的文案（如「签到成功」），没有就用本地文案兜底
    message.success(result.data.msg ?? t('sign.success'))
  } finally {
    signingIn.value = false
  }
}

/// 读配置：IPC 偶尔在窗口刚起来时失败，重试一次；仍失败只能停在加载页（没有配置发不出命令）
async function loadConfig(): Promise<Config | undefined> {
  for (let attempt = 0; attempt < 2; attempt += 1) {
    try {
      return await commands.getConfig()
    } catch (error) {
      console.error('读取配置失败', error)
      await new Promise((resolve) => window.setTimeout(resolve, 300))
    }
  }
  return undefined
}

const refreshing = ref(false)
const searchPane = ref<InstanceType<typeof SearchPane>>()
const favoritePane = ref<InstanceType<typeof FavoritePane>>()
const overviewPane = ref<InstanceType<typeof FavoritesOverviewPane>>()
const followingPane = ref<InstanceType<typeof FollowingPane>>()
const followedWorksPane = ref<InstanceType<typeof FollowingPane>>()
const rankingPane = ref<InstanceType<typeof RankingPane>>()
const serialPane = ref<InstanceType<typeof WeeklySerialPane>>()
const tempPane = ref<InstanceType<typeof TemporaryPane>>()
const galleryPane = ref<InstanceType<typeof GalleryPane>>()

async function refreshWindow() {
  if (store.detailOpen || refreshing.value || !store.config || readerShowing.value || novelReaderShowing.value) return
  if (store.currentTabName === 'following' || store.currentTabName === 'following-works') {
    const pane = store.currentTabName === 'following' ? followingPane : followedWorksPane
    refreshing.value = true
    try { await pane.value?.refresh() } finally { refreshing.value = false }
    return
  }
  if (overviewPane.value?.isRemoving() || favoritePane.value?.isBusy()) {
    message.warning(t('refresh.busy'))
    return
  }
  refreshing.value = true
  const failures: string[] = []
  async function check(label: string, work: () => unknown) {
    try { if (await work() !== false) return } catch { /* keep the last successful result */ }
    failures.push(t(label))
  }
  try {
    const user = store.userProfile
    if (user || store.config.autoLogin) {
      await check('refresh.profile', async () => {
        const result = await commands.getUserProfile()
        if (store.userProfile !== user || result.status === 'error') return false
        if (user) {
          if (user.uid !== result.data.uid) return false
          Object.assign(user, result.data)
        } else if (store.config?.autoLogin) {
          markAuthReady()
          store.userProfile = result.data
        }
      })
    }
    // Session-dependent work is skipped on a failed identity check. Public and local views still refresh.
    const jobs: Promise<void>[] = []
    if (user && !failures.length && store.userProfile === user) jobs.push(
      check('refresh.favorite', () => favoritePane.value?.refresh()),
      check('refresh.folders', () => refreshFavoriteFolders(true)),
      check('refresh.sign', refreshSignStatus),
      check('refresh.notifications', refreshNotifications),
    )
    jobs.push(
      check('refresh.search', () => searchPane.value?.refresh()),
      check('refresh.ranking', () => rankingPane.value?.getRanking()),
      check('refresh.week', () => rankingPane.value?.refreshWeekly()),
      check('refresh.serial', () => serialPane.value?.refresh()),
      check('overview.title', () => overviewPane.value?.refresh()),
      check('shelf.temp', () => tempPane.value?.refresh()),
      check('shelf.gallery', () => galleryPane.value?.refresh()),
    )
    if (classificationScope.value.accountUid) jobs.push(check('refresh.tags', classificationScope.value.loadClassification))
    await Promise.all(jobs)
    refreshBookmarks()
    if (failures.length) message.warning(t('refresh.failed', { names: failures.join('、') }), { duration: 6000 })
    else message.success(t('refresh.done'))
  } finally { refreshing.value = false }
}
function onRefreshKey(e: KeyboardEvent) {
  if (e.key !== 'F5') return
  e.preventDefault()
  if (!e.repeat && !document.querySelector('[role="dialog"]')) void refreshWindow()
}
let profileTimer: number | undefined
function onProfileUpdate() {
  window.clearTimeout(profileTimer)
  profileTimer = window.setTimeout(async () => {
    if (!store.userProfile) return
    if (overviewPane.value?.isRemoving() || favoritePane.value?.isBusy() || refreshing.value) {
      onProfileUpdate()
      return
    }
    await Promise.allSettled([
      favoritePane.value?.refresh(), overviewPane.value?.refresh(), classificationScope.value.loadClassification(),
    ])
  }, 1200)
}
const stopLocalUpdates = listen('overview-local-changed', () => {
  refreshBookmarks()
  if (store.currentTabName === 'favorites-overview') void overviewPane.value?.refresh()
}).catch(() => undefined)
const stopProfileRefresh = listen('overview-profile-updated', onProfileUpdate).catch(() => undefined)
onMounted(() => window.addEventListener('keydown', onRefreshKey, true))
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onRefreshKey, true)
  window.clearTimeout(profileTimer)
  void stopLocalUpdates.then(stop => stop?.())
  void stopProfileRefresh.then(stop => stop?.())
})

/// 主窗口尺寸监听：退出时解绑，注册失败只记日志
let unlistenResize: (() => void) | undefined
onBeforeUnmount(() => unlistenResize?.())

onMounted(async () => {
  // 屏蔽浏览器右键菜单
  document.oncontextmenu = (event) => {
    event.preventDefault()
  }
  const config = await loadConfig()
  if (config === undefined) {
    return
  }
  // 记下这份配置，避免这次赋值又触发一次"没变化"的保存
  store.config = config
  lastSavedConfig = JSON.stringify(config)
  // 界面语言跟着配置走
  setLocale(config.language)

  void invoke<{ suggestedLogin: boolean }>('get_account_profiles')
    .then(({ suggestedLogin }) => {
      if (suggestedLogin && store.userProfile === undefined) loginDialogShowing.value = true
    })
    .catch((error: unknown) => console.warn(error))

  // 主窗口尺寸跟着配置走
  void getCurrentWindow()
    .onResized(rememberWindowSize)
    .then((unlisten) => {
      unlistenResize = unlisten
    })
    .catch((error: unknown) => console.error('监听窗口尺寸失败', error))
  if (store.config.autoLogin) {
    // 只有「登录后 / 没主动退出」才自动恢复；主动退出会把 autoLogin 关掉
    const restored = await commands.getUserProfile()
    if (restored.status === 'ok') {
      markAuthReady()
      store.userProfile = restored.data
      return
    }
    // 闲置超过七天：这次强制退出，不再自动登录，等用户手动登
    const expired = await commands.takeSessionExpired()
    if (expired.status === 'ok' && expired.data) {
      return
    }
    // 恢复不了（换过账号/退出过）再退回账号密码登录
    if (store.config.username !== '' && store.config.password !== '') {
      const result = await commands.login(store.config.username, store.config.password)
      if (result.status === 'error') {
        // 启动阶段自动登录失败多为网络还没热起来：只记日志，不弹给用户
        console.error(result.error)
        return
      }
      markAuthReady()
      store.userProfile = result.data
      message.success(t('app.autoLoginSuccess'))
    }
  }
})
</script>

<template>
  <div v-if="store.config === undefined" class="h-screen flex items-center justify-center text-orange">
    <loading-spinner :size="16" />
  </div>
  <div v-else class="h-screen flex flex-col overflow-hidden">
    <ComicContextMenu />
    <DesktopShell
      :refreshing="refreshing"
      :signed-today="signedToday"
      :signing-in="signingIn"
      :unread="hasUnreadNotification"
      @refresh="refreshWindow"
      @login="loginDialogShowing = true"
      @accounts="accountProfilesShowing = true"
      @settings="settingsDialogShowing = true"
      @about="aboutDialogShowing = true"
      @sign="signInNow">
      <ShellPage name="search" :key="'search-' + locale">
        <SearchPane ref="searchPane" />
      </ShellPage>
      <ShellPage name="ai" lazy>
        <AiPane @configure="settingsPanel?.showAI()" @vectors="settingsPanel?.showVectors()" />
      </ShellPage>
      <ShellPage name="favorite" :key="'favorite-' + locale">
        <FavoritePane ref="favoritePane" />
      </ShellPage>
      <ShellPage name="favorites-overview" lazy>
        <FavoritesOverviewPane ref="overviewPane" :active="store.currentTabName === 'favorites-overview'" />
      </ShellPage>
      <ShellPage name="following" lazy>
        <FollowingPane ref="followingPane" :active="store.currentTabName === 'following'" />
      </ShellPage>
      <ShellPage name="following-works" lazy>
        <FollowingPane ref="followedWorksPane" feed :active="store.currentTabName === 'following-works'" />
      </ShellPage>
      <ShellPage name="classification" lazy>
        <LocalClassificationPane :key="classificationScope.key" />
      </ShellPage>
      <ShellPage name="temporary" lazy>
        <TemporaryPane ref="tempPane" :active="store.currentTabName === 'temporary' && !store.readerTarget" />
      </ShellPage>
      <ShellPage name="gallery" lazy>
        <GalleryPane ref="galleryPane" :active="store.currentTabName === 'gallery' && !store.readerTarget" />
      </ShellPage>
      <ShellPage name="weekly" :key="'weekly-' + locale">
        <RankingPane ref="rankingPane" />
      </ShellPage>
      <ShellPage name="comments" :key="'comments-' + locale" v-if="showGlobalComments">
        <CommentsPane />
      </ShellPage>
      <ShellPage name="serial" :key="'serial-' + locale">
        <WeeklySerialPane ref="serialPane" />
      </ShellPage>
      <ShellPage name="novel" :key="'novel-' + locale">
        <NovelPane />
      </ShellPage>
      <ShellPage name="downloaded" :key="'downloaded-' + locale">
        <DownloadedPane />
      </ShellPage>
    </DesktopShell>
    <DetailDrawer v-if="store.detailOpen"
      :personal="store.currentTabName === 'favorites-overview' && store.pickedComic
        ? overviewPane?.detailRow(store.pickedComic.id) : undefined"
      @edit="id => overviewPane?.editFromDetail(id)" />
    <!-- 列表模式下封面悬停预览的大图 -->
    <CoverPreview v-if="store.coverPreview && store.comicLayout === 'list'" />
    <comic-reader
      v-if="store.readerTarget !== undefined"
      v-model:showing="readerShowing"
      :comic="store.readerTarget?.comic"
      :comic-id="store.readerTarget?.comicId" />
    <novel-reader
      v-if="store.novelReaderTarget !== undefined"
      v-model:showing="novelReaderShowing"
      :target="store.novelReaderTarget" />
    <SettingsDialog ref="settingsPanel" v-model:showing="settingsDialogShowing" />
    <LocalClassificationDialog :key="classificationScope.key" />
    <LoginDialog v-model:showing="loginDialogShowing" />
    <AccountProfilesDialog
      v-model:showing="accountProfilesShowing"
      :save-config="saveConfigNow"
      @login="loginDialogShowing = true" />
    <AboutDialog v-model:showing="aboutDialogShowing" />
  </div>
</template>

<style scoped>
:global(.n-notification-main__header) {
  @apply break-words;
}

:deep(.n-tabs-nav) {
  @apply px-2;
}
</style>
