<script setup lang="ts">
import SimilarBooks from '../ai/SimilarBooks.vue'
import { openComicMenu } from '../components/comicActions.ts'
import BookmarkBadge from '../components/BookmarkBadge.vue'
import { refreshBookmarks } from '../bookmarks.ts'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { NAlert, NButton, NButtonGroup, NIcon, NCheckbox, NEmpty, NInput, NModal, NPagination, NSelect, NTag, useDialog, useMessage } from 'naive-ui'
import { PhDotsThree, PhFunnelSimple, PhMagnifyingGlass, PhUsers, PhArchive, PhImage, PhList, PhSquaresFour, PhTag } from '@phosphor-icons/vue'
import { useGridColumns } from '../comicGrid.ts'
import { classificationScope, openClassificationEditor } from '../localClassification.ts'
import { PROTOCOL_BASE } from '../reader/protocol.ts'
import OverviewRemovalDialog from '../dialogs/OverviewRemovalDialog.vue'
import { commands } from '../bindings.ts'
import { useI18n } from '../i18n.ts'
import { openComicDetail } from '../openComicDetail.ts'
import { useStore } from '../store.ts'

interface Membership {
  folders: number[]
  rank: number | null
  confirmed: boolean
}
interface AccountSnapshot {
  username: string
  syncedAt: number
  limited: boolean
  folders: Record<string, string>
  customTags: string[]
}
interface ScanProgress { folder: number; folders: number; segment: number; segments: number; page: number; pages: number; attempt: number }
interface ScanReport {
  read: number
  retries: number
  duplicates: number
  missing: number
  limited: boolean
  firstIssue: { folder: number; page: number; count: number; total: number | null; firstCount: number; firstTotal: number; received: number } | null
}
const scanProgress = ref<ScanProgress>()
const scanReport = ref<ScanReport>()
interface Note { alias: string; description: string }
interface Overview {
  notes?: Record<string, Note>
  changes?: Record<string, Record<string, { present: boolean; at: number }>>
  epoch?: string
  hidden?: number[]
  accounts: Record<string, AccountSnapshot>
  comics: Record<string, {
    title: string
    author: string
    tags: string[] | null
    customTags: string[]
    sources: Record<string, { favorite: Membership | null; customTags: string[] }>
  }>
}
interface Row extends Note {
  id: number
  title: string
  author: string
  updated: number
  tags: string[] | null
  customTags: string[]
  memberships: { uid: string; account: AccountSnapshot; entry: Membership | null; customTags: string[] }[]
}
type Sort = 'recent' | 'title' | 'author' | 'tag' | 'customTag' | 'accounts'
type Batch = 'download' | 'copy'

const props = defineProps<{ active: boolean }>()
const store = useStore()
const { t, locale } = useI18n()
const dialog = useDialog()
const message = useMessage()

const archive = ref<Overview>({ accounts: {}, comics: {} })
const operation = ref('')
const error = ref('')
const batchProgress = ref('')
const batchErrors = ref<string[]>([])
const batchStopped = ref(false)
const keyword = ref('')
const account = ref<string | null>(null)
const folder = ref<number | null>(null)
const tag = ref<string | null>(null)
const customTag = ref<string | null>(null)
const membership = ref<'all' | 'duplicates' | 'unique' | 'hidden'>('all')
const sort = ref<Sort>('recent')
const selected = ref(new Set<number>())
const page = ref(1)
const pageSize = 40
const similarId = ref<number>()
const currentUid = computed(() => store.userProfile?.uid)
const collator = computed(() => new Intl.Collator(locale.value, { numeric: true }))
const accountOptions = computed(() => Object.entries(archive.value.accounts).map(([value, item]) => ({
  value, label: item.username,
})))
const folderOptions = computed(() => Object.entries(archive.value.accounts[account.value ?? '']?.folders ?? {}).map(
  ([value, label]) => ({ value: Number(value), label }),
))
const tagOptions = computed(() => {
  const tags = new Set(Object.values(archive.value.comics).flatMap((book) => book.tags ?? []))
  return Array.from(tags).sort(collator.value.compare).map((value) => ({ value, label: value }))
})
const customTagOptions = computed(() => {
  const names = new Map<string, string>()
  for (const row of allRows.value.values()) {
    for (const name of row.customTags) {
      if (!names.has(name.toLowerCase())) names.set(name.toLowerCase(), name)
    }
  }
  return Array.from(names, ([value, label]) => ({ value, label }))
    .sort((a, b) => collator.value.compare(a.label, b.label))
})
const sortOptions = computed(() => (['recent', 'title', 'author', 'tag', 'customTag', 'accounts'] as const)
  .map((value) => ({ value, label: t('overview.sort.' + value) })))
const scopes = ['all', 'duplicates', 'unique', 'hidden'] as const
const panel = ref<'accounts' | 'archive' | 'filters'>()
function togglePanel(name: NonNullable<typeof panel.value>) {
  panel.value = panel.value === name ? undefined : name
}
const activeFilters = computed(() => [folder.value, tag.value, customTag.value].filter(v => v !== null).length)

const allRows = computed(() => {
  const rows = new Map<number, Row>()
  for (const [comicId, book] of Object.entries(archive.value.comics)) {
    const id = Number(comicId)
    const memberships = Object.entries(book.sources).map(([uid, source]) => ({
      uid, account: archive.value.accounts[uid], entry: source.favorite, customTags: source.customTags,
    }))
    const customTags = account.value === null ? book.customTags : book.sources[account.value]?.customTags ?? []
    const updated = Math.max(0, ...memberships.map((source) => source.account.syncedAt))
    const note = archive.value.notes?.[comicId] ?? { alias: '', description: '' }
    rows.set(id, { id, ...note, title: book.title, author: book.author, tags: book.tags, customTags, updated, memberships })
  }
  return rows
})

function confirmedCount(row: Row) {
  return row.memberships.filter(({ entry }) => entry?.confirmed).length
}

const confirmedCounts = computed(() => {
  const counts = new Map<string, number>()
  for (const book of Object.values(archive.value.comics)) {
    for (const [uid, source] of Object.entries(book.sources)) {
      if (source.favorite?.confirmed) counts.set(uid, (counts.get(uid) ?? 0) + 1)
    }
  }
  return counts
})

function rank(row: Row) {
  let first = Number.MAX_SAFE_INTEGER
  for (const { uid, entry } of row.memberships) {
    if ((account.value !== null && uid !== account.value) || !entry?.confirmed) continue
    if (entry.rank !== null) first = Math.min(first, entry.rank)
    else {
      // A new single-book entry has no server rank until the next full scan.
      const change = archive.value.changes?.[uid]?.[row.id]
      if (change?.present) first = Math.min(first, -change.at)
    }
  }
  return first
}

const rows = computed(() => {
  const query = keyword.value.trim().toLowerCase()
  const compare = collator.value.compare
  const hidden = new Set(archive.value.hidden ?? [])
  const visible = Array.from(allRows.value.values()).filter((row) => {
    if (hidden.has(row.id) !== (membership.value === 'hidden')) return false
    if (account.value !== null && !row.memberships.some(({ uid, entry }) =>
      uid === account.value && (folder.value === null || entry?.folders.includes(folder.value)))) return false
    const confirmed = confirmedCount(row)
    if (membership.value === 'duplicates' && confirmed < 2) return false
    if (membership.value === 'unique' && (confirmed !== 1 || row.memberships.length !== 1)) return false
    if (tag.value !== null && !row.tags?.includes(tag.value)) return false
    if (customTag.value !== null && !row.customTags.some((name) => name.toLowerCase() === customTag.value)) return false
    return query === '' || [String(row.id), row.title, row.alias, row.description, row.author, ...(row.tags ?? []), ...row.customTags]
      .some((value) => value.toLowerCase().includes(query))
  })
  return visible.sort((left, right) => {
    switch (sort.value) {
      case 'title': return compare(left.alias || left.title, right.alias || right.title) || left.id - right.id
      case 'author': return compare(left.author, right.author) || compare(left.title, right.title)
      case 'tag':
      case 'customTag': {
        const key = sort.value === 'tag' ? 'tags' : 'customTags'
        return Number(!left[key]?.length) - Number(!right[key]?.length)
          || compare(left[key]?.[0] ?? '', right[key]?.[0] ?? '') || compare(left.title, right.title)
      }
      case 'accounts': return confirmedCount(right) - confirmedCount(left) || compare(left.title, right.title)
      default: return rank(left) - rank(right) || right.updated - left.updated || right.id - left.id
    }
  })
})

const missingTags = computed(() => rows.value.filter((row) => row.tags === null && row.memberships.some((m) => m.entry !== null)))
const visiblePage = computed(() => rows.value.slice((page.value - 1) * pageSize, page.value * pageSize))
const allPageSelected = computed(() => visiblePage.value.length > 0
  && visiblePage.value.every((row) => selected.value.has(row.id)))
const somePageSelected = computed(() => visiblePage.value.some((row) => selected.value.has(row.id)))
const viewKey = 'shelf.overview.layout'
const layout = ref<'cards' | 'table'>(localStorage.getItem(viewKey) === 'table' ? 'table' : 'cards')
watch(layout, value => { localStorage.setItem(viewKey, value) })
const grid = ref<HTMLElement>()
const automaticGrid = useGridColumns(grid, () => store.gridItemWidth)
const gridStyle = computed(() => store.favoriteGridColumns === 'auto'
  ? automaticGrid.value : { gridTemplateColumns: 'repeat(' + store.favoriteGridColumns + ', minmax(0, 1fr))' })
const epoch = computed(() => archive.value.epoch ?? '')
const coverIds = ref(new Set<number>())
const brokenCovers = ref(new Set<number>())
const coverBusy = ref(false)
const coverProgress = ref('')
let coverRun = 0
// Global archive counts use the same confirmation rules as the filtered result.
const scopeCounts = computed(() => {
  const counts = { all: 0, duplicates: 0, unique: 0, hidden: 0 }
  const hidden = new Set(archive.value.hidden ?? [])
  for (const row of allRows.value.values()) {
    if (hidden.has(row.id)) { counts.hidden++; continue }
    counts.all++
    const n = confirmedCount(row)
    if (n >= 2) counts.duplicates++
    if (n === 1 && row.memberships.length === 1) counts.unique++
  }
  return counts
})
const missingCovers = computed(() => [...allRows.value.keys()].filter(id => !coverIds.value.has(id) || brokenCovers.value.has(id)))
function coverURL(id: number) {
  return PROTOCOL_BASE + '/overview-cover/' + (epoch.value || 'initial') + '/' + id + '.jpg'
}
function hasCover(id: number) {
  return coverIds.value.has(id) && !brokenCovers.value.has(id)
}
function stopCovers() {
  coverRun++
  coverBusy.value = false
  coverProgress.value = ''
}
async function refreshCovers() {
  const version = epoch.value
  try {
    const ids = await invoke<number[]>('overview_cover_index', { epoch: version })
    if (version === epoch.value) coverIds.value = new Set(ids)
  } catch (e) { coverProgress.value = String(e) }
}
async function fillCovers(onlyUid?: string) {
  const run = ++coverRun
  const version = epoch.value
  const missing = new Set(missingCovers.value.filter(id => !onlyUid || archive.value.comics[id]?.sources[onlyUid]?.favorite?.confirmed))
  const total = missing.size
  coverBusy.value = total > 0
  coverProgress.value = ''
  let failed = 0
  try {
    while (run === coverRun && missing.size) {
      const visible = visiblePage.value.map(row => row.id).filter(id => missing.has(id))
      const batch = visible.slice(0, 8)
      if (!batch.length) {
        for (const id of missing) { batch.push(id); if (batch.length === 24) break }
      }
      coverProgress.value = t('overviewCovers.progress', { done: total - missing.size, total, failed })
      const ready = await invoke<number[]>('fetch_overview_covers', { epoch: version, ids: batch, repair: batch.filter(id => brokenCovers.value.has(id)) })
      if (epoch.value !== version) return
      if (run !== coverRun) { if (!coverBusy.value && !operation.value) await refreshCovers(); return }
      for (const id of batch) {
        missing.delete(id)
        if (ready.includes(id)) {
          coverIds.value.add(id)
          brokenCovers.value.delete(id)
        } else failed++
      }
    }
    if (run === coverRun && total) coverProgress.value = t('overviewCovers.done', { count: total - failed, failed })
  } catch (reason) {
    if (run === coverRun) coverProgress.value = String(reason)
  } finally {
    if (run === coverRun) coverBusy.value = false
  }
}
function resetFilters() {
  keyword.value = ''
  account.value = null
  folder.value = null
  tag.value = null
  customTag.value = null
  membership.value = 'all'
  page.value = 1
  selected.value = new Set()
}
function switchScope(next: typeof membership.value) {
  if (operation.value || membership.value === next) return
  if (next === 'hidden' || membership.value === 'hidden') resetFilters()
  membership.value = next
}
function filterByTag(name: string) {
  customTag.value = name.toLowerCase()
  panel.value = 'filters'
}
function resetScreen() {
  stopCovers()
  resetFilters()
  brokenCovers.value.clear()
  coverIds.value.clear()
  sort.value = 'recent'
  failedBooks.value.clear()
  retryToken.value = ''
  batchErrors.value = []
  batchProgress.value = ''
  batchStopped.value = true
  draft.value = undefined
}
function confirmClear() {
  if (operation.value || draft.value) return
  const version = epoch.value
  dialog.warning({
    title: t('overviewCovers.clear'),
    content: t('overviewCovers.warning', { count: allRows.value.size, accounts: accountOptions.value.length }),
    negativeText: t('common.cancel'),
    positiveText: t('overviewCovers.confirm'),
    maskClosable: false,
    onPositiveClick: async () => {
      if (operation.value || version !== epoch.value) return
      stopCovers()
      await applyArchive('clear', () => invoke<Overview>('clear_favorites_overview', { epoch: version }))
      if (error.value) {
        const reason = error.value
        await reload()
        error.value = reason
      } else message.success(t('overviewCovers.cleared'))
    },
  })
}
const editing = ref<(Note & { id: number; title: string; epoch: string })>()
function editNote(row: Row) {
  editing.value = { id: row.id, title: row.title, epoch: epoch.value, alias: row.alias, description: row.description }
}
async function saveNote() {
  if (!editing.value || operation.value) return
  const { id, epoch: version, alias, description } = editing.value
  await applyArchive('note', () => invoke<Overview>('save_overview_note', {
    comicId: id, epoch: version, note: { alias, description },
  }))
  if (!error.value) {
    editing.value = undefined
    message.success(t('note.saved'))
  } else message.error(error.value)
}
function rowMenu(event: MouseEvent, row: Row) {
  if (operation.value || draft.value) return
  openComicMenu(event, {
    id: row.id, title: row.title, author: row.author, editNote: () => editNote(row),
    selected: selected.value.has(row.id), select: () => setSelection([row.id], !selected.value.has(row.id)),
  })
}
function ownerText(row: Row) {
  return row.memberships.map(({account, entry}) => accountLabel(account, entry)).join(' / ')
}
function canEdit(row: Row) {
  return (!account.value || account.value === currentUid.value) && row.memberships.some(({uid,entry}) => uid === currentUid.value && entry?.confirmed)
}
function refreshOnFocus() {
  if (props.active && !draft.value && !operation.value) void reload()
}
onMounted(() => window.addEventListener('focus', refreshOnFocus))
onBeforeUnmount(() => { stopCovers(); window.removeEventListener('focus', refreshOnFocus) })
watch(() => classificationScope.value.comicToClassify.value, (next, previous) => {
  if (!next && previous && props.active && !operation.value) void reload()
})

const hasAccountLimit = computed(() => Object.values(archive.value.accounts).some((item) => item.limited))
watch(account, () => { folder.value = null; customTag.value = null })
watch([keyword, account, folder, tag, customTag, membership, sort], () => { page.value = 1 })
watch(rows, (values) => { page.value = Math.min(page.value, Math.max(1, Math.ceil(values.length / pageSize))) })
watch(() => props.active, (active) => { if (active) void reload() }, { immediate: true })

function setSelection(ids: number[], checked: boolean) {
  const next = new Set(selected.value)
  for (const id of ids) {
    if (checked) next.add(id)
    else next.delete(id)
  }
  selected.value = next
}

async function applyArchive(name: string, request: () => Promise<Overview | null>) {
  if (operation.value !== '') return
  error.value = ''
  scanReport.value = undefined
  operation.value = name
  try {
    const result = await request()
    if (result !== null) {
      if ((result.epoch ?? '') !== epoch.value || name === 'clear') resetScreen()
      archive.value = result
      refreshBookmarks()
      await refreshCovers()
      if (name === 'sync') void fillCovers(currentUid.value)
      selected.value = new Set([...selected.value].filter((id) => allRows.value.has(id)))
    }
  } catch (cause) {
    error.value = String(cause)
  } finally {
    operation.value = ''
  }
}

function reload() {
  return applyArchive('read', () => invoke<Overview>('get_favorites_overview'))
}

function syncCurrent() {
  const accountUid = currentUid.value
  if (accountUid === undefined) return
  return applyArchive('sync', async () => {
    scanReport.value = undefined
    scanProgress.value = undefined
    const stop = await listen<ScanProgress>('overview-sync-progress', ({ payload }) => {
      if (operation.value === 'sync' && currentUid.value === accountUid) scanProgress.value = payload
    }).catch(() => undefined)
    try {
      const result = await invoke<Overview & { syncReport?: ScanReport }>('sync_favorites_overview', { accountUid })
      if (currentUid.value !== accountUid) return null
      scanReport.value = result.syncReport
      if (result.syncReport?.limited) message.warning(t('syncScan.notice'))
      else message.success(t('overview.synced'))
      return result
    } finally {
      stop?.()
      scanProgress.value = undefined
    }
  })
}

function transferArchive(exportFile: boolean) {
  return applyArchive(exportFile ? 'export' : 'import', async () => {
    const result = await invoke<Overview | null>('transfer_favorites_overview_file', { export: exportFile })
    if (result !== null) message.success(t(exportFile ? 'overview.exported' : 'overview.imported'))
    return result
  })
}

function fetchTags() {
  const ids = missingTags.value.slice(0, 100).map(({ id }) => id)
  return applyArchive('tags', () => invoke<Overview>('fetch_favorites_overview_tags', { ids }))
}

function confirmBatch(kind: Batch) {
  const user = store.userProfile
  const ids = [...selected.value]
  if (user === undefined || ids.length === 0 || operation.value !== '' || selectionOutside.value) return
  dialog.warning({
    title: t('overview.' + kind),
    content: t('overview.' + kind + 'Confirm', { count: ids.length, account: user.username }),
    positiveText: t('overview.' + kind),
    negativeText: t('common.cancel'),
    onPositiveClick: () => { void runBatch(kind, ids, user.uid) },
  })
}

async function runBatch(kind: Batch, ids: number[], uid: string) {
  if (operation.value !== '' || selectionOutside.value || currentUid.value !== uid ||
    ids.length !== selected.value.size || ids.some(id => !selected.value.has(id))) return
  operation.value = kind
  retryToken.value = ''
  failedBooks.value = new Set()
  batchStopped.value = false
  batchErrors.value = []
  const succeeded: number[] = []
  let processed = 0
  batchProgress.value = t('overview.progress', { done: 0, count: ids.length })
  try {
    for (const id of ids) {
      if (batchStopped.value || currentUid.value !== uid) break
      try {
        if (kind === 'download') {
          await invoke('queue_favorites_overview_download', { accountUid: uid, comicId: id })
          succeeded.push(id)
        } else {
          const result = await commands.toggleFavorite(id, true, uid)
          if (result.status === 'error') batchErrors.value.push(`JM${id} · ${result.error.message}`)
          else if (!result.data) batchErrors.value.push(`JM${id} · ${t('overview.copyUnconfirmed')}`)
          else succeeded.push(id)
        }
      } catch (cause) {
        batchErrors.value.push(`JM${id} · ${String(cause)}`)
      }
      processed++
      batchProgress.value = t('overview.progress', { done: processed, count: ids.length })
    }
  } finally {
    operation.value = ''
    setSelection(succeeded, false)
    batchProgress.value = t('overview.batchResult', {
      success: succeeded.length, failed: batchErrors.value.length, remaining: ids.length - processed,
    })
    if (kind === 'copy' && succeeded.length > 0) {
      store.invalidateFavorites(uid)
      await reload()
    }
  }
}

interface RemovalDraft { uid: string; ids: number[]; smart: boolean; filtered: boolean; retry?: string }
interface Preview { token: string; ids: number[]; count: number; smart: boolean }
interface Outcome { id: number; name: string; state: 'removed' | 'absent' | 'failed'; reason: string; remaining: number; finished: boolean; halt: boolean }
const draft = ref<RemovalDraft>()
const duplicateIds = computed(() => rows.value.filter(row => confirmedCount(row) >= 2).map(row => row.id))
const retryToken = ref('')
const failedBooks = ref(new Set<number>())
const busyRemoval = computed(() => ['remove', 'prepare', 'copy', 'sync'].includes(operation.value))
const selectionOutside = computed(() => {
  const filtered = new Set(rows.value.map((row) => row.id))
  return [...selected.value].some(id => !filtered.has(id))
})
const hiddenView = computed(() => membership.value === 'hidden')
watch(hiddenView, () => { selected.value = new Set() })
watch(currentUid, () => {
  scanReport.value = undefined
  stopCovers()
  draft.value = undefined
  retryToken.value = ''
  batchStopped.value = true
  selected.value = new Set()
})

async function changeHidden() {
  const ids = [...selected.value]
  if (!ids.length || selectionOutside.value) return
  const hidden = !hiddenView.value
  await applyArchive('hide', () => invoke<Overview>('set_overview_hidden', { ids, hidden, epoch: epoch.value }))
  if (!error.value) {
    setSelection(ids, false)
    message.success(t(hidden ? 'overview.hiddenDone' : 'overview.restored', { count: ids.length }))
  }
}

function openRemoval(smart: boolean, retry = false) {
  const uid = currentUid.value
  if (!uid || operation.value || draft.value || (!retry && selectionOutside.value)) return
  const filtered = smart && !selected.value.size
  const ids = retry ? [] : filtered ? [...duplicateIds.value] : [...selected.value]
  if (!retry && !ids.length) return
  error.value = ''
  draft.value = { uid, ids, smart, filtered, retry: retry ? retryToken.value : undefined }
}

async function runRemoval(plan: Preview) {
  const uid = currentUid.value
  if (!uid || draft.value?.uid !== uid || !plan.count || operation.value) return
  draft.value = undefined
  operation.value = 'remove'
  batchErrors.value = []
  batchStopped.value = false
  failedBooks.value = new Set()
  retryToken.value = ''
  let removed = 0, absent = 0, remaining = plan.count
  const finished = new Set<number>()
  const progress = () => t('overview.removeProgress', { removed, absent, remaining, failed: batchErrors.value.length })
  batchProgress.value = progress()
  try {
    while (remaining > 0 && !batchStopped.value && currentUid.value === uid) {
      const item = await invoke<Outcome>('next_overview_removal', { token: plan.token })
      if (item.remaining !== remaining - 1) throw new Error(t('overview.stale'))
      remaining = item.remaining
      if (item.state === 'removed') removed++
      else if (item.state === 'absent') absent++
      else {
        failedBooks.value.add(item.id)
        batchErrors.value.push('JM' + item.id + ' · ' + item.name + ' · ' + item.reason)
      }
      // The backend visits all accounts for one comic before it moves to the next.
      if (item.finished && !failedBooks.value.has(item.id)) finished.add(item.id)
      batchProgress.value = progress()
      if (item.halt) { message.error(item.reason, { duration: 12000 }); break }
    }
  } catch (cause) {
    message.error(String(cause))
  } finally {
    if (batchErrors.value.length && currentUid.value === uid) retryToken.value = plan.token
    operation.value = ''
    setSelection([...finished], false)
    await reload()
    batchProgress.value = progress()
  }
}

defineExpose({
  detailRow: (id: number) => allRows.value.get(id),
  editFromDetail(id: number) {
    const row = allRows.value.get(id)
    if (row && !operation.value) editNote(row)
  },
  refresh: async () => { if (operation.value) return false; await reload(); return !error.value },
  isRemoving: () => busyRemoval.value || !!draft.value,
})

function accountLabel(owner: AccountSnapshot, entry: Membership | null) {
  if (entry === null) return [owner.username, t('overview.classificationOnly')].join(' · ')
  const folders = entry.folders.map((id) => owner.folders[id]).filter(Boolean)
  return [owner.username, ...folders, ...(!entry.confirmed ? [t('overview.unconfirmed')] : [])].join(' · ')
}
</script>

<template>
  <section class="overview-library px-3 py-3 flex flex-col gap-3">
    <n-modal v-if="editing" show preset="card" style="width: min(560px, 94vw)" :title="t('note.edit')"
      :mask-closable="false" :close-on-esc="!operation" :closable="!operation" @close="editing = undefined"
      @update:show="v => { if (!v && !operation) editing = undefined }">
      <div class="flex flex-col gap-2">
        <div class="opacity-70 break-words">JM{{ editing.id }} · {{ editing.title }}</div>
        <strong>{{ t('note.alias') }}</strong>
        <n-input v-model:value="editing.alias" :placeholder="t('note.aliasHint')" :maxlength="200" clearable show-count />
        <strong>{{ t('note.description') }}</strong>
        <n-input v-model:value="editing.description" type="textarea" :rows="7" :maxlength="10000" show-count
          :placeholder="t('note.descHint')" />
        <div class="text-xs opacity-70">{{ t('note.hint') }}</div>
      </div>
      <template #footer>
        <div class="flex justify-end gap-2">
          <n-button :disabled="!!operation" @click="editing = undefined">{{ t('cross.cancel') }}</n-button>
          <n-button type="primary" :disabled="!!operation" :loading="operation === 'note'" @click="saveNote">{{ t('note.save') }}</n-button>
        </div>
      </template>
    </n-modal>
    <SimilarBooks v-if="similarId" :id="similarId" :uid="account || ''" @close="similarId=undefined" />
    <OverviewRemovalDialog v-if="draft" v-bind="draft" @ready="token => retryToken = token"
      @cancel="draft = undefined" @confirm="runRemoval" />
    <header class="library-head">
      <nav class="library-tabs">
        <button v-for="scope in scopes" :key="scope" type="button" :disabled="!!operation"
          :aria-pressed="membership === scope" :title="t('overview.scope.' + scope)" @click="switchScope(scope)">
          {{ t('libraryUI.' + scope) }} <small>{{ scopeCounts[scope] }}</small>
        </button>
      </nav>
      <div class="library-actions">
        <n-button size="small" quaternary :aria-expanded="panel === 'accounts'" @click="togglePanel('accounts')">
          <template #icon><PhUsers /></template>{{ t('libraryUI.accounts') }}
        </n-button>
        <n-button size="small" :aria-expanded="panel === 'archive'" @click="togglePanel('archive')">
          <template #icon><PhArchive /></template>{{ t('libraryUI.archive') }}
        </n-button>
        <n-button type="primary" size="small" :loading="operation === 'sync'"
          :disabled="currentUid === undefined || operation !== ''" @click="syncCurrent">{{ t('overview.sync') }}</n-button>
      </div>
    </header>
    <div v-if="panel === 'accounts'" class="library-panel">
      <span v-if="!accountOptions.length">{{ t('overview.empty') }}</span>
    <div v-if="accountOptions.length > 0" class="flex gap-2 flex-wrap text-xs">
      <n-tag v-for="(snapshot, uid) in archive.accounts" :key="uid" :bordered="false" size="small">
        {{ snapshot.username }}{{ snapshot.limited ? ' *' : '' }} · {{ !snapshot.syncedAt ? (confirmedCounts.get(uid) ? t('overview.partial') : t('overview.classificationOnly')) : t('overview.accountStatus', {
          count: confirmedCounts.get(uid) ?? 0,
          time: new Date(snapshot.syncedAt).toLocaleString(locale),
        }) }}
      </n-tag>
    </div>

    </div>
    <div v-if="panel === 'archive'" class="library-panel">
      <n-button size="small" :disabled="!!operation" @click="reload">{{ t('overview.reload') }}</n-button>
        <n-button size="small" :loading="operation === 'import'" :disabled="operation !== ''" @click="transferArchive(false)">
          {{ t('overview.import') }}
        </n-button>
        <n-button size="small" :loading="operation === 'export'" :disabled="operation !== '' || accountOptions.length === 0" @click="transferArchive(true)">
          {{ t('overview.export') }}
        </n-button>
      <n-button class="ml-auto" size="small" type="error" quaternary :disabled="!!operation || !!draft" @click="confirmClear">
        {{ t('overviewCovers.clear') }}
      </n-button>
    </div>
    <div v-if="coverBusy || missingCovers.length" class="library-actions">
      <n-button v-if="coverBusy" size="small" @click="stopCovers">{{ t('overviewCovers.pause') }}</n-button>
      <n-button v-else-if="missingCovers.length" size="small" :disabled="!!operation" :title="t('overviewCovers.coverHint')"
        @click="fillCovers()">{{ t('overviewCovers.fetch', { count: missingCovers.length }) }}</n-button>
      <span v-if="!coverBusy" class="text-xs opacity-75">{{ t('overviewCovers.coverHint') }}</span>
    </div>
    <div v-if="coverProgress" class="text-xs opacity-80" role="status">{{ coverProgress }}</div>
    <n-alert v-if="error !== ''" type="error" role="alert">{{ error }}</n-alert>
    <div v-if="operation === 'sync'" role="status" class="text-sm">
      {{ scanProgress ? t('syncScan.progress', { ...scanProgress }) : t('syncScan.checking') }}
      <span v-if="scanProgress && scanProgress.attempt > 1"> · {{ t('syncScan.retry', { count: scanProgress.attempt }) }}</span>
      <div class="text-xs opacity-75">{{ t('syncScan.hint') }}</div>
    </div>
    <n-alert v-if="scanReport" :type="scanReport.limited ? 'warning' : 'success'" closable @close="scanReport = undefined">
      {{ t('syncScan.done', { read: scanReport.read, retries: scanReport.retries, duplicates: scanReport.duplicates }) }}
      <span v-if="scanReport.missing">{{ t('syncScan.missing', { count: scanReport.missing }) }}</span>
      <span v-if="scanReport.limited">{{ t('syncScan.partial') }}</span>
      <div v-if="scanReport.firstIssue" class="text-xs mt-1">
        {{ t('syncScan.issue', { ...scanReport.firstIssue, total: scanReport.firstIssue.total ?? '—' }) }}
        {{ t('syncScan.hint') }}
      </div>
    </n-alert>
    <n-alert v-if="hasAccountLimit && !scanReport?.limited" type="warning">{{ t('overview.limited') }}</n-alert>
    <div v-if="retryToken" class="flex items-center gap-2 text-sm">
      <n-button type="warning" size="small" :disabled="!!operation || !currentUid" @click="openRemoval(false, true)">{{ t('overview.retry') }}</n-button>
      <span>{{ t('overview.retryHint') }}</span>
    </div>
    <div v-if="batchProgress !== ''" class="flex items-center gap-2 text-sm" role="status">
      {{ batchProgress }}
      <n-button v-if="operation === 'copy' || operation === 'download' || operation === 'remove'" size="tiny" @click="batchStopped = true">{{ t('overview.stop') }}</n-button>
    </div>
    <details v-if="batchErrors.length > 0" class="text-sm">
      <summary class="cursor-pointer">{{ t('overview.failures') }}</summary>
      <ul class="max-h-40 overflow-auto">
        <li v-for="failure in batchErrors" :key="failure">{{ failure }}</li>
      </ul>
    </details>

    <n-empty v-if="allRows.size === 0" class="my-10" :description="t('overview.empty')" />
    <template v-else>
      <div class="library-search">
        <n-input v-model:value="keyword" clearable size="small" :placeholder="t('overview.search')">
          <template #prefix><PhMagnifyingGlass :size="17" /></template>
        </n-input>
        <n-select v-model:value="account" :options="accountOptions" clearable size="small" :placeholder="t('overview.account')" />
        <n-button size="small" :type="activeFilters || panel === 'filters' ? 'primary' : 'default'"
          :aria-expanded="panel === 'filters'" @click="togglePanel('filters')">
          <template #icon><PhFunnelSimple /></template>{{ t('libraryUI.filter') }}{{ activeFilters ? ' · ' + activeFilters : '' }}
        </n-button>
        <n-select v-model:value="sort" :options="sortOptions" size="small" />
      <n-button-group size="small">
        <n-button :type="layout === 'cards' ? 'primary' : 'default'" @click="layout = 'cards'">
          <template #icon><n-icon><PhSquaresFour /></n-icon></template>{{ t('overviewCovers.cards') }}
        </n-button>
        <n-button :type="layout === 'table' ? 'primary' : 'default'" @click="layout = 'table'">
          <template #icon><n-icon><PhList /></n-icon></template>{{ t('overviewCovers.table') }}
        </n-button>
      </n-button-group>
      </div>
      <div v-if="panel === 'filters'" class="library-panel">
        <n-select v-if="folderOptions.length > 0" v-model:value="folder" :options="folderOptions" clearable size="small" :placeholder="t('overview.folder')" />
        <n-select v-model:value="tag" filterable clearable :options="tagOptions" size="small" :placeholder="t('overview.tag')" />
        <n-select v-model:value="customTag" filterable clearable :options="customTagOptions" size="small" :placeholder="t('overview.customTag')" />
        <n-button size="small" quaternary @click="account = folder = tag = customTag = null; keyword = ''">{{ t('libraryUI.reset') }}</n-button>
          <n-button v-if="missingTags.length > 0" size="tiny" :loading="operation === 'tags'" :disabled="operation !== ''" @click="fetchTags">
            {{ t('overview.fetchTags', { count: Math.min(100, missingTags.length) }) }}
          </n-button>
        <span class="text-xs opacity-75">{{ t('overview.tagHint') }}</span>
      </div>
      <div class="library-actions text-xs">
        <n-checkbox v-if="layout === 'cards'" :checked="allPageSelected" :indeterminate="somePageSelected && !allPageSelected"
          :disabled="!!operation || !visiblePage.length" @update:checked="v => setSelection(visiblePage.map(row => row.id), v)">
          {{ t('overview.selectPage') }}
        </n-checkbox>
        <span>{{ t('overview.count', { visible: rows.length, total: allRows.size, selected: selected.size }) }}</span>
        <n-button size="tiny" :disabled="rows.length === 0 || operation !== ''"
          @click="setSelection(rows.map((row) => row.id), true)">{{ t('overview.selectFiltered') }}</n-button>
          <n-button size="small" secondary type="warning" :disabled="!currentUid || !!operation || selectionOutside || hiddenView || (!selected.size && !duplicateIds.length)"
            @click="openRemoval(true)">{{ t('cleanup.title') }}</n-button>
      </div>
      <div v-if="selectionOutside" class="text-xs text-orange-600">{{ t('overview.outside') }}</div>
      <div v-if="hiddenView" class="text-xs opacity-75">{{ t('overview.hiddenHint') }}</div>
      <n-empty v-if="rows.length === 0" class="my-10" :description="t('overview.noMatches')" />
      <div v-else-if="layout === 'cards'" ref="grid" class="overview-grid grid" :style="gridStyle">
        <article @contextmenu="rowMenu($event, row)" class="overview-card" v-for="row in visiblePage" :key="row.id" :class="{ chosen: selected.has(row.id) }">
          <div class="cover-box">
            <button type="button" class="cover-open" :title="row.title" @click="openComicDetail(row.id)">
              <img v-if="hasCover(row.id)" :src="coverURL(row.id)" :alt="row.title" loading="lazy" decoding="async"
                @error="brokenCovers.add(row.id)" />
              <span v-else class="cover-empty"><PhImage :size="28" />JM{{ row.id }}</span>
              <span v-if="confirmedCount(row) > 1" class="owners-badge">{{ t('overviewCovers.owners', { count: confirmedCount(row) }) }}</span>
            </button>
            <BookmarkBadge :id="row.id" class="cursor-pointer" @click="openComicDetail(row.id)" />
            <n-checkbox class="cover-check" :aria-label="row.title" :checked="selected.has(row.id)" :disabled="!!operation"
              @update:checked="value => setSelection([row.id], value)" />
          </div>
          <div class="card-info">
            <div class="flex gap-1 items-start">
              <button class="card-title" type="button" :title="row.title" @click="openComicDetail(row.id)">{{ row.alias || row.title }}</button>
              <button class="row-more" type="button" :title="t('interface.moreActions')" :disabled="!!operation"
                @click.stop="rowMenu($event, row)"><PhDotsThree weight="bold" :size="19" /></button>
            </div>
            <div v-if="row.alias" class="truncate opacity-65" :title="row.title">{{ row.title }}</div>
            <button v-if="!hiddenView && confirmedCount(row)" type="button" class="similar-link mr-2" :disabled="!!operation" @click="similarId=row.id">{{ t('vec.similar') }}</button>
            <button type="button" class="note-link" :disabled="!!operation" @click="editNote(row)">{{ t('note.edit') }}</button>
            <div v-if="row.description" class="note-preview" :title="row.description">{{ row.description }}</div>
            <div class="truncate opacity-75" :title="row.author">{{ row.author || '—' }} · JM{{ row.id }}</div>
            <div class="truncate" :title="ownerText(row)">{{ ownerText(row) }}</div>
            <div v-if="failedBooks.has(row.id)" class="text-orange-600">{{ t('overview.removalFailed') }}</div>
            <div class="tag-strip" :title="row.customTags.join(' · ')">
              <button v-if="canEdit(row)" type="button" class="edit-tag" :disabled="!!operation"
                :title="t('overviewCovers.edit')" :aria-label="t('overviewCovers.edit')"
                @click="openClassificationEditor(row.id, row.title, row.author)"><PhTag :size="15" /></button>
              <span v-if="!row.customTags.length" class="truncate">{{ t('overviewCovers.untagged') }}</span>
              <button v-for="name in row.customTags" :key="name" type="button" class="custom-chip"
                :title="t('libraryUI.byTag') + ' · ' + name" :disabled="!!operation" @click="filterByTag(name)">{{ name }}</button>
            </div>
            <div v-if="row.tags?.length" class="truncate opacity-65" :title="row.tags.join(' · ')">{{ row.tags.join(' · ') }}</div>
          </div>
        </article>
      </div>
      <div v-else class="overflow-x-auto">
        <table class="w-full border-collapse text-left text-sm">
          <thead>
            <tr class="overview-rule">
              <th scope="col" class="px-1 py-2">
                <n-checkbox :aria-label="t('overview.selectPage')" :checked="allPageSelected"
                  :indeterminate="somePageSelected && !allPageSelected" :disabled="operation !== ''"
                  @update:checked="(checked) => setSelection(visiblePage.map((row) => row.id), checked)" />
              </th>
              <th scope="col" class="px-2 py-2">{{ t('overview.comic') }}</th>
              <th scope="col" class="px-2 py-2">{{ t('overview.account') }}</th>
              <th scope="col" class="px-2 py-2">{{ t('overview.customTag') }}</th>
              <th scope="col" class="px-2 py-2">{{ t('overview.tag') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in visiblePage" :key="row.id" class="overview-rule" :class="{ chosen: selected.has(row.id) }" @contextmenu="rowMenu($event, row)">
              <td class="px-1 py-2">
                <n-checkbox :aria-label="row.title" :checked="selected.has(row.id)" :disabled="operation !== ''"
                  @update:checked="(checked) => setSelection([row.id], checked)" />
              </td>
              <td class="px-2 py-2 min-w-40">
                <div class="flex items-center gap-2">
                  <button class="mini-cover" type="button" :aria-label="row.title" @click="openComicDetail(row.id)">
                    <img v-if="hasCover(row.id)" :src="coverURL(row.id)" loading="lazy" :alt="row.title" @error="brokenCovers.add(row.id)" />
                    <PhImage v-else :size="20" />
                    <BookmarkBadge :id="row.id" />
                  </button>
                  <div class="min-w-26">
                <button class="row-more" type="button" :title="t('interface.moreActions')" :disabled="!!operation"
                @click.stop="rowMenu($event, row)"><PhDotsThree weight="bold" :size="19" /></button>
                <n-button text type="primary" class="overview-title" @click="openComicDetail(row.id)">{{ row.alias || row.title }}</n-button>
                <div v-if="row.alias" class="text-xs opacity-65 break-words">{{ row.title }}</div>
                <button v-if="!hiddenView && confirmedCount(row)" type="button" class="similar-link mr-2" :disabled="!!operation" @click="similarId=row.id">{{ t('vec.similar') }}</button>
                <button type="button" class="note-link" :disabled="!!operation" @click="editNote(row)">{{ t('note.edit') }}</button>
                <div v-if="row.description" class="note-preview" :title="row.description">{{ row.description }}</div>
                <div class="opacity-70 text-xs">{{ row.author }} · JM{{ row.id }}</div>
                <n-tag v-if="failedBooks.has(row.id)" size="small" type="warning">{{ t('overview.removalFailed') }}</n-tag>
                  </div>
                </div>
              </td>
              <td class="px-2 py-2 min-w-25">
                <div v-for="{ uid, account: owner, entry, customTags } in row.memberships" :key="uid"
                  :title="customTags.join(' · ')" :class="entry?.confirmed ? '' : 'opacity-65'">
                  {{ accountLabel(owner, entry) }}
                </div>
              </td>
              <td class="px-2 py-2 min-w-25">
                <div class="tag-strip"><span v-if="!row.customTags.length">—</span><button v-for="name in row.customTags" :key="name" type="button" class="custom-chip"
                :title="t('libraryUI.byTag') + ' · ' + name" :disabled="!!operation" @click="filterByTag(name)">{{ name }}</button></div>
              </td>
              <td class="px-2 py-2 min-w-20">
                {{ row.tags?.join(' · ') || (row.tags || !row.memberships.some((m) => m.entry) ? '—' : t('overview.tagsMissing')) }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <n-pagination v-if="rows.length > pageSize" v-model:page="page" :page-size="pageSize" :item-count="rows.length" />
    </template>
    <div v-if="selected.size" class="selection-bar library-actions">
      <strong>{{ t('favorite.selected', { count: selected.size }) }}</strong>
        <n-button size="tiny" :disabled="selected.size === 0 || operation !== ''" @click="selected = new Set()">{{ t('overview.clear') }}</n-button>
        <div class="ml-auto flex flex-wrap items-center gap-2">
          <n-button size="small" :disabled="!selected.size || !!operation || selectionOutside" @click="changeHidden">
            {{ t(hiddenView ? 'overview.restore' : 'overview.hide') }}
          </n-button>
          <n-button type="error" secondary size="small" :disabled="!selected.size || !currentUid || !!operation || selectionOutside"
            @click="openRemoval(false)">{{ t('overview.remove') }}</n-button>
          <n-button size="small" :disabled="selected.size === 0 || currentUid === undefined || operation !== '' || selectionOutside" @click="confirmBatch('download')">
            {{ t('overview.download') }}
          </n-button>
          <n-button size="small" :disabled="selected.size === 0 || currentUid === undefined || operation !== '' || selectionOutside" @click="confirmBatch('copy')">
            {{ t('overview.copy') }}
          </n-button>
        </div>
      </div>

  </section>
</template>

<style scoped>
.similar-link { padding:2px 0; border:0; background:none; font-size:12px; color:var(--shell-hot); cursor:pointer; }
.note-link { padding: 2px 0; border: 0; background: transparent; font-size: 12px; color: var(--ui-hot, #a4520c); cursor: pointer; }
:global(html[data-shelf-dark]) .note-link { color: var(--ui-hot, #ffb572); }
.note-link:hover { text-decoration: underline; }
.note-preview { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere; opacity: .85; }
.overview-card { min-width: 0; container-type: inline-size; }
.overview-grid { gap: 22px clamp(8px, 1vw, 17px); }
.cover-box { border-radius: 9px; box-shadow: 0 2px 6px #17182116; }
.overview-card.chosen .cover-box { outline: 2px solid var(--shell-accent); outline-offset: 1px; }
@container (width < 110px) {
  .owners-badge { display: none; }
  .card-info .card-title { font-size: 13px; }
  .card-info .tag-strip { max-height: 50px; overflow: auto; }
}
.row-more { float: right; display: grid; place-items: center; border-radius: 6px; width: 22px; height: 22px;
  color: var(--shell-dim); background: none; border: none; cursor: pointer; padding: 0; }
.row-more:hover { color: var(--shell-hot); background: var(--shell-hover); }
.custom-chip { border: 0; padding: 2px 7px; font-size: 12px; line-height: 18px; border-radius: 7px; background: var(--shell-tint);
  color: var(--shell-hot); cursor: pointer; max-width: 100%; white-space: nowrap; text-overflow: ellipsis; overflow: hidden; }
.custom-chip:nth-of-type(3n+2) { color: light-dark(#206556, #8bdfc2); background: #2eb79022; }
.custom-chip:nth-of-type(3n+3) { color: light-dark(#7455a3, #c6a7f9); background: #9460d522; }
.custom-chip:hover { box-shadow: inset 0 0 0 1px currentColor; }
.overview-rule:hover { background: var(--shell-side); }
.overview-rule.chosen { background: var(--shell-tint); }
thead { color: var(--shell-dim); background: var(--shell-side); }
.library-head, .library-actions, .library-panel, .library-tabs { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
.library-head { justify-content: space-between; padding-bottom: 9px; border-bottom: 1px solid var(--shell-line); }
.library-tabs { gap: 3px; }
.library-tabs button { display: flex; gap: 6px; align-items: center; border-radius: 8px; padding: 7px 10px;
  cursor: pointer; color: var(--shell-dim); background: transparent; border: 0; font-size: 14px; }
.library-tabs button:hover { background: var(--shell-hover); }
.library-tabs button[aria-pressed=true] { background: var(--shell-tint); color: var(--shell-hot); font-weight: 600; }
.library-tabs small { font-variant-numeric: tabular-nums; opacity: .82; }
.library-panel { border-radius: 10px; padding: 10px; background: var(--shell-side); }
.library-panel :deep(.n-select) { width: auto; min-width: 140px; flex: 1; }
.library-search { display: grid; align-items: center; gap: 8px; grid-template-columns: minmax(160px,1fr) minmax(110px,17%) auto minmax(110px,16%) auto; }
.library-search :deep(.n-input) { background: var(--shell-side); min-height: 32px; align-items: center; border-radius: 8px; }
.overview-library { container-type: inline-size; color: var(--shell-ink); }
@container (width < 780px) {
  .library-search { grid-template-columns: minmax(105px,1fr) auto minmax(110px,1fr) auto; }
  .library-search :deep(.n-input) { grid-column: 1 / -1; }
}
.selection-bar { position: sticky; bottom: 8px; z-index: 8; }


.cover-box, .mini-cover { position: relative; aspect-ratio: 3 / 4; overflow: hidden; background: #8881; }
.cover-open, .cover-empty, .cover-open img, .mini-cover img { display: flex; width: 100%; height: 100%; align-items: center; justify-content: center; object-fit: cover; }
.cover-open, .card-title, .mini-cover, .edit-tag { cursor: pointer; border: none; background-color: transparent; color: inherit; padding: 0; }
.cover-empty { flex-direction: column; gap: 6px; font-size: 12px; opacity: .65; background: #8881; }
.cover-open img { transition: transform .2s; }
.cover-open:hover img { transform: scale(1.045); }
.cover-check { position: absolute; top: 6px; right: 6px; padding: 4px; border-radius: 5px; background: #1117; --n-color-checked: var(--ui-primary, #2685ed) !important; --n-border-checked: 1px solid var(--ui-primary, #2685ed) !important; }
.owners-badge { position: absolute; left: 6px; bottom: 6px; color: white; background: #171717bd; padding: 2px 6px; border-radius: 4px; font-size: 11px; }
.card-info { padding: 7px 0; font-size: 12px; line-height: 1.6; }
.card-title { flex: 1; min-width: 0; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; text-align: left; font-size: 15px; font-weight: 600; line-height: 1.4; overflow-wrap: anywhere; }
.card-title:hover, .edit-tag:hover { color: var(--ui-hot, #fa8124); }
.tag-strip { display: flex; flex-wrap: wrap; margin-block: 4px; align-items: center; gap: 4px; color: var(--ui-hot, #a4520c); }
:global(html[data-shelf-dark]) .tag-strip { color: var(--ui-hot, #ffb572); }
.edit-tag { display: grid; place-items: center; padding: 3px; border-radius: 4px; background-color: var(--ui-tint, #fa81241a); }
.mini-cover { display: block; width: 54px; border-radius: 4px; flex-shrink: 0; background: #8882; }

.overview-rule {
  border-bottom: 1px solid color-mix(in srgb, currentColor 16%, transparent);
}
.overview-title {
  white-space: normal;
  text-align: left;
  overflow-wrap: anywhere;
}
</style>
