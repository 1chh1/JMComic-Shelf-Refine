<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import {
  PhArrowsOutSimple, PhArrowsInSimple, PhArrowClockwise, PhBookOpen, PhBooks, PhCalendarDots, PhChartBar,
  PhClockCounterClockwise, PhClockCountdown, PhDownloadSimple, PhGearSix, PhHardDrives,
  PhImageSquare, PhImages, PhInfo, PhList, PhMagnifyingGlass, PhMoon, PhSidebar, PhSquaresFour, PhStar,
  PhSparkle, PhSun, PhTag, PhUser, PhCaretDown, PhX, PhUsers, PhStack,
} from '@phosphor-icons/vue'
import { useSoutubot } from '../search/soutubot'
import { NAvatar, NSpin } from 'naive-ui'
import { useStore } from '../store.ts'
import { useI18n } from '../i18n.ts'
import type { CurrentTabName } from '../types.ts'
import { hideCoverPreviewNow } from '../components/coverPreview.ts'
import HistoryPopover from '../dialogs/HistoryPopover.vue'
import DownloadStatusBar from '../components/DownloadStatusBar.vue'
import ProgressesPane from '../panes/ProgressesPane/ProgressesPane.vue'
import { version } from '../../package.json'

defineProps<{ refreshing: boolean; signingIn: boolean; signedToday?: boolean; unread: boolean }>()
const emit = defineEmits<{ refresh: []; sign: []; login: []; accounts: []; settings: []; about: [] }>()
const store = useStore()
const { t } = useI18n()

const launchSoutu = useSoutubot()
const groups = [
  { label: 'shell.discover', pages: [
    ['search', 'tab.search', PhMagnifyingGlass], ['ai', 'ai.title', PhSparkle], ['weekly', 'tab.ranking', PhChartBar],
    ['serial', 'mobile.weeklyUpdate', PhCalendarDots], ['novel', 'tab.novel', PhBookOpen],
  ] },
  { label: 'shell.collection', pages: [
    ['favorite', 'tab.favorite', PhStar], ['favorites-overview', 'overview.title', PhSquaresFour],
    ['following', 'following.title', PhUsers], ['following-works', 'following.feed', PhStack],
    ['classification', 'classification.title', PhTag], ['temporary', 'shelf.temp', PhClockCountdown],
  ] },
  { label: 'shell.library', pages: [
    ['downloaded', 'tab.downloaded', PhHardDrives], ['gallery', 'shelf.gallery', PhImages],
  ] },
] as const
const titles = new Map<CurrentTabName, string>()
for (const group of groups) for (const [key, name] of group.pages) titles.set(key, name)
const pageTitle = computed(() => t(titles.get(store.currentTabName) ?? 'tab.search'))
const scope = computed(() => {
  switch (store.currentTabName) {
    case 'favorites-overview': return t('shell.overview')
    case 'following':
    case 'following-works':
    case 'classification':
    case 'favorite': return store.userProfile ? t('shell.current') : t('shell.signedOut')
    case 'temporary':
    case 'gallery': return t('shell.shared')
    case 'downloaded': return t('shell.files')
    default: return ''
  }
})

const width = ref(window.innerWidth)
const overlay = computed(() => width.value < 800)
const narrow = computed(() => width.value < 1100)
const drawer = ref(false)
const history = ref(false)
const tasksWide = ref(false)
watch(() => store.progressDrawerExpanded, open => {
  if (open) history.value = false
  else tasksWide.value = false
})
const rail = ref<HTMLElement>()
const menuButton = ref<HTMLButtonElement>()
const historyPanel = ref<HTMLElement>()
const historyButton = ref<HTMLButtonElement>()
const pref = 'view:refineSidebar:'
function preference(key: string, fallback: boolean) {
  try {
    const value = localStorage.getItem(pref + key)
    return value === null ? fallback : value === '1'
  } catch { return fallback }
}
// Folding on a second, narrower window should not change the wide-screen layout.
const foldedWide = ref(preference('wide', false))
const foldedNarrow = ref(preference('narrow', true))
const folded = computed(() => !overlay.value && (narrow.value ? foldedNarrow.value : foldedWide.value))
const taskCount = computed(() =>
  [...store.progresses.values()].filter(p => p.state !== 'Completed').length +
  [...store.exportProgresses.values()].filter(p => p.state !== 'End').length)
function resize() {
  width.value = window.innerWidth
  if (!overlay.value) drawer.value = false
}
function toggleFold() {
  if (overlay.value) return closeDrawer()
  const value = !folded.value
  const key = narrow.value ? 'narrow' : 'wide'
  if (narrow.value) foldedNarrow.value = value
  else foldedWide.value = value
  try { localStorage.setItem(pref + key, value ? '1' : '0') } catch { /* session-only preference */ }
}
function openDrawer() {
  history.value = false
  hideCoverPreviewNow()
  drawer.value = true
  nextTick(() => rail.value?.querySelector<HTMLButtonElement>('[aria-current="page"]')?.focus())
}
function closeDrawer() {
  if (!drawer.value) return
  drawer.value = false
  nextTick(() => menuButton.value?.focus())
}
function navigate(page: CurrentTabName) {
  closeDrawer()
  store.progressDrawerExpanded = false
  history.value = false
  store.currentTabName = page
}
watch([() => store.currentTabName, () => store.detailOpen], () => {
  hideCoverPreviewNow()
  drawer.value = history.value = false
})
function toggleHistory() {
  const show = !history.value
  closeDrawer()
  if (show) store.progressDrawerExpanded = false
  history.value = show
  if (show) nextTick(() => historyPanel.value?.focus())
}
function outside(event: PointerEvent) {
  const target = event.target as Node
  if (!historyPanel.value?.contains(target) && !historyButton.value?.contains(target)) history.value = false
}
function onKey(event: KeyboardEvent) {
  if (event.defaultPrevented || store.detailOpen || store.readerTarget || store.novelReaderTarget || (!history.value && !drawer.value && !store.progressDrawerExpanded)) return
  if (event.key === 'Escape') {
    if (document.querySelector('.n-dialog, .n-modal, .n-dropdown-menu')) return
    if (history.value) {
      history.value = false
      nextTick(() => (overlay.value ? menuButton.value : historyButton.value)?.focus())
    } else if (drawer.value) closeDrawer()
    else store.progressDrawerExpanded = false
    event.preventDefault()
  }
}
onMounted(() => {
  window.addEventListener('resize', resize)
  window.addEventListener('keydown', onKey)
  document.addEventListener('pointerdown', outside, true)
})
onBeforeUnmount(() => {
  window.removeEventListener('resize', resize)
  window.removeEventListener('keydown', onKey)
  document.removeEventListener('pointerdown', outside, true)
})
</script>

<template>
  <div :inert="store.detailOpen" class="desktop-shell" :class="{ 'is-folded': folded, 'is-overlay': overlay }">
    <div class="shell-work">
      <button v-if="overlay && drawer" class="nav-mask" :aria-label="t('shell.close')" @click="closeDrawer" tabindex="-1" />
      <nav v-show="!overlay || drawer" ref="rail" id="desktop-navigation" :aria-label="t('shell.navigation')" class="shell-rail">
        <div class="brand">
          <button v-if="folded" class="brand-icon" :title="t('shell.expand')" :aria-label="t('shell.expand')" @click="toggleFold"><PhBooks /></button>
          <template v-else>
            <span class="brand-icon"><PhBooks /></span><strong>Refine</strong>
            <button class="shell-icon push" :title="t('shell.collapse')" :aria-label="t('shell.collapse')" @click="toggleFold">
              <PhX v-if="overlay" /><PhSidebar v-else />
            </button>
          </template>
        </div>
        <div v-for="group in groups" :key="group.label" class="nav-group">
          <div class="group-title">{{ t(group.label) }}</div>
          <template v-for="[id, name, icon] in group.pages" :key="id">
          <button class="nav-link" :data-nav="id"
            :aria-current="store.currentTabName === id ? 'page' : undefined" :aria-label="t(name)" :title="t(name)" @click="navigate(id)">
            <component :is="icon" /><span class="nav-text">{{ t(name) }}</span>
          </button>
          <button v-if="id==='ai'" class="nav-link" data-tool="soutubot" :title="t('soutu.title')" :aria-label="t('soutu.title')"
            @click="closeDrawer(); launchSoutu()">
            <PhImageSquare /><span class="nav-text">{{ t('soutu.title') }} ↗</span>
          </button>
          </template>
        </div>
        <div class="nav-tools">
          <button class="nav-link" ref="historyButton" data-tool="history" :aria-pressed="history" :title="t('tab.history')" :aria-label="t('tab.history')" @click="toggleHistory">
            <PhClockCounterClockwise /><span class="nav-text">{{ t('tab.history') }}</span>
          </button>
          <button class="nav-link" data-tool="tasks" :aria-pressed="store.progressDrawerExpanded" :title="t('shell.tasks')" :aria-label="t('shell.tasks')"
            @click="closeDrawer(); store.progressDrawerExpanded = !store.progressDrawerExpanded">
            <PhDownloadSimple /><span class="nav-text">{{ t('shell.tasks') }}</span>
            <span v-if="taskCount" class="task-count">{{ taskCount > 99 ? '99+' : taskCount }}</span>
          </button>
          <button class="nav-link" data-tool="settings" :title="t('shell.settings')" :aria-label="t('shell.settings')" @click="closeDrawer(); emit('settings')">
            <PhGearSix /><span class="nav-text">{{ t('shell.settings') }}</span><span v-if="unread" class="red-dot" :title="t('account.notificationNew')" />
          </button>
          <button class="nav-link" data-tool="about" :title="t('app.about')" :aria-label="t('app.about')" @click="closeDrawer(); emit('about')">
            <PhInfo /><span class="nav-text">{{ t('app.about') }}</span><span class="build-label">{{ version }}</span>
          </button>
        </div>
      </nav>

      <main class="shell-main" :inert="drawer">
        <header class="shell-header">
          <button v-if="overlay" ref="menuButton" class="shell-icon" :aria-label="t('shell.navigation')" :title="t('shell.navigation')"
            aria-controls="desktop-navigation" :aria-expanded="drawer" @click="openDrawer"><PhList /></button>
          <h1>{{ pageTitle }}</h1><span v-if="scope" class="scope">{{ scope }}</span>
          <div class="header-actions">
            <button v-if="!store.userProfile" class="shell-action login" @click="emit('login')"><PhUser />{{ t('app.login') }}</button>
            <button class="shell-action" :disabled="refreshing" :title="t('refresh.button') + ' (F5)'" :aria-label="t('refresh.button')" @click="emit('refresh')">
              <n-spin v-if="refreshing" :size="16" /><PhArrowClockwise v-else /><span>{{ t('refresh.button') }}</span>
            </button>
            <button class="shell-icon" data-action="theme" :title="t(store.darkMode ? 'shell.light' : 'shell.dark')"
              :aria-label="t(store.darkMode ? 'shell.light' : 'shell.dark')" @click="store.setDarkMode(!store.darkMode)">
              <PhSun v-if="store.darkMode" /><PhMoon v-else />
            </button>
            <button v-if="store.userProfile && signedToday === false" class="shell-action sign" :disabled="signingIn" @click="emit('sign')">
              <n-spin v-if="signingIn" :size="14" />{{ t('sign.button') }}
            </button>
            <div class="header-separator"></div>
            <button class="shell-action account" data-tool="accounts" :title="t('accountProfiles.title')" @click="emit('accounts')">
              <n-avatar v-if="store.userProfile?.photo" round :size="28" :src="store.userProfile.photo" />
              <span v-else class="initial">{{ store.userProfile?.username?.slice(0, 1) || 'R' }}</span>
              <span class="account-name">{{ store.userProfile?.username || t('accountProfiles.title') }}</span><PhCaretDown :size="13" />
            </button>
          </div>
        </header>
        <div class="shell-pages"><slot /></div>
        <!-- Task events must continue to arrive when the panel is collapsed. -->
        <div v-show="store.progressDrawerExpanded && !store.detailOpen && !store.readerTarget && !store.novelReaderTarget" class="shell-tasks" :class="{ expanded: tasksWide }"
          role="region" :aria-label="t('shell.tasks')">
          <div class="task-heading">
            <PhDownloadSimple /><strong>{{ t('shell.tasks') }}</strong>
            <button class="shell-icon" :title="t(tasksWide ? 'resource.collapse' : 'resource.expand')" @click="tasksWide = !tasksWide">
              <PhArrowsInSimple v-if="tasksWide" /><PhArrowsOutSimple v-else />
            </button>
            <button class="shell-icon" :title="t('shelf.close')" @click="store.progressDrawerExpanded = false"><PhX /></button>
          </div>
          <ProgressesPane />
        </div>
      </main>
    </div>
    <footer :inert="drawer">
      <DownloadStatusBar v-model:expanded="store.progressDrawerExpanded" />
    </footer>
    <div v-if="history" ref="historyPanel" class="shell-history" tabindex="-1">
      <HistoryPopover active @close="history = false" />
    </div>
  </div>
</template>

<style scoped src="./shell.css"></style>
