<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { NAlert, NButton, NCheckbox, NEmpty, NInput, NPagination, NSelect, NTag, useDialog, useMessage } from 'naive-ui'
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
interface Overview {
  accounts: Record<string, AccountSnapshot>
  comics: Record<string, {
    title: string
    author: string
    tags: string[] | null
    customTags: string[]
    sources: Record<string, { favorite: Membership | null; customTags: string[] }>
  }>
}
interface Row {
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
const membership = ref<'all' | 'duplicates' | 'unique'>('all')
const sort = ref<Sort>('recent')
const selected = ref(new Set<number>())
const page = ref(1)
const pageSize = 40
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
const membershipOptions = computed(() => (['all', 'duplicates', 'unique'] as const)
  .map((value) => ({ value, label: t('overview.scope.' + value) })))

const allRows = computed(() => {
  const rows = new Map<number, Row>()
  for (const [comicId, book] of Object.entries(archive.value.comics)) {
    const id = Number(comicId)
    const memberships = Object.entries(book.sources).map(([uid, source]) => ({
      uid, account: archive.value.accounts[uid], entry: source.favorite, customTags: source.customTags,
    }))
    const customTags = account.value === null ? book.customTags : book.sources[account.value]?.customTags ?? []
    const updated = Math.max(0, ...memberships.map((source) => source.account.syncedAt))
    rows.set(id, { id, title: book.title, author: book.author, tags: book.tags, customTags, updated, memberships })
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
    if ((account.value === null || uid === account.value) && entry?.confirmed && entry.rank !== null) {
      first = Math.min(first, entry.rank)
    }
  }
  return first
}

const rows = computed(() => {
  const query = keyword.value.trim().toLowerCase()
  const compare = collator.value.compare
  const visible = Array.from(allRows.value.values()).filter((row) => {
    if (account.value !== null && !row.memberships.some(({ uid, entry }) =>
      uid === account.value && (folder.value === null || entry?.folders.includes(folder.value)))) return false
    const confirmed = confirmedCount(row)
    if (membership.value === 'duplicates' && confirmed < 2) return false
    if (membership.value === 'unique' && (confirmed !== 1 || row.memberships.length !== 1)) return false
    if (tag.value !== null && !row.tags?.includes(tag.value)) return false
    if (customTag.value !== null && !row.customTags.some((name) => name.toLowerCase() === customTag.value)) return false
    return query === '' || [String(row.id), row.title, row.author, ...(row.tags ?? []), ...row.customTags]
      .some((value) => value.toLowerCase().includes(query))
  })
  return visible.sort((left, right) => {
    switch (sort.value) {
      case 'title': return compare(left.title, right.title) || left.id - right.id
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
  operation.value = name
  try {
    const result = await request()
    if (result !== null) {
      archive.value = result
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
    const result = await invoke<Overview>('sync_favorites_overview', { accountUid })
    message.success(t('overview.synced'))
    return result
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
  if (user === undefined || ids.length === 0 || operation.value !== '') return
  dialog.warning({
    title: t('overview.' + kind),
    content: t('overview.' + kind + 'Confirm', { count: ids.length, account: user.username }),
    positiveText: t('overview.' + kind),
    negativeText: t('common.cancel'),
    onPositiveClick: () => { void runBatch(kind, ids, user.uid) },
  })
}

async function runBatch(kind: Batch, ids: number[], uid: string) {
  if (operation.value !== '') return
  operation.value = kind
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
    if (kind === 'copy' && succeeded.length > 0) batchProgress.value += ' · ' + t('overview.resync')
  }
}

function accountLabel(owner: AccountSnapshot, entry: Membership | null) {
  if (entry === null) return [owner.username, t('overview.classificationOnly')].join(' · ')
  const folders = entry.folders.map((id) => owner.folders[id]).filter(Boolean)
  return [owner.username, ...folders, ...(!entry.confirmed ? [t('overview.unconfirmed')] : [])].join(' · ')
}
</script>

<template>
  <section class="mx-auto max-w-7xl px-3 py-3 flex flex-col gap-3">
    <div class="flex items-center justify-between gap-2 flex-wrap">
      <div class="flex items-center flex-wrap gap-2">
        <n-button type="primary" size="small" :loading="operation === 'sync'"
          :disabled="currentUid === undefined || operation !== ''" @click="syncCurrent">
          {{ t('overview.sync') }}
        </n-button>
        <n-button size="small" :disabled="operation !== ''" @click="reload">{{ t('overview.reload') }}</n-button>
      </div>
      <div class="flex items-center gap-2">
        <n-button size="small" :loading="operation === 'import'" :disabled="operation !== ''" @click="transferArchive(false)">
          {{ t('overview.import') }}
        </n-button>
        <n-button size="small" :loading="operation === 'export'" :disabled="operation !== '' || accountOptions.length === 0" @click="transferArchive(true)">
          {{ t('overview.export') }}
        </n-button>
      </div>
    </div>

    <div class="text-xs opacity-75">{{ t('overview.tagHint') }}</div>
    <n-alert v-if="error !== ''" type="error" role="alert">{{ error }}</n-alert>
    <n-alert v-if="hasAccountLimit" type="warning">{{ t('overview.limited') }}</n-alert>
    <div v-if="accountOptions.length > 0" class="flex gap-2 flex-wrap text-xs">
      <n-tag v-for="(snapshot, uid) in archive.accounts" :key="uid" :bordered="false" size="small">
        {{ snapshot.username }}{{ snapshot.limited ? ' *' : '' }} · {{ !snapshot.syncedAt ? t('overview.classificationOnly') : t('overview.accountStatus', {
          count: confirmedCounts.get(uid) ?? 0,
          time: new Date(snapshot.syncedAt).toLocaleString(locale),
        }) }}
      </n-tag>
    </div>

    <n-empty v-if="allRows.size === 0" class="my-10" :description="t('overview.empty')" />
    <template v-else>
      <div class="grid grid-cols-[repeat(auto-fit,minmax(150px,1fr))] gap-2">
        <n-input v-model:value="keyword" clearable size="small" :placeholder="t('overview.search')" />
        <n-select v-model:value="account" :options="accountOptions" clearable size="small" :placeholder="t('overview.account')" />
        <n-select v-if="folderOptions.length > 0" v-model:value="folder" :options="folderOptions" clearable size="small" :placeholder="t('overview.folder')" />
        <n-select v-model:value="membership" :options="membershipOptions" size="small" />
        <n-select v-model:value="tag" filterable clearable :options="tagOptions" size="small" :placeholder="t('overview.tag')" />
        <n-select v-model:value="customTag" filterable clearable :options="customTagOptions" size="small" :placeholder="t('overview.customTag')" />
        <n-select v-model:value="sort" :options="sortOptions" size="small" />
      </div>
      <div class="flex items-center gap-2 flex-wrap text-sm">
        <span>{{ t('overview.count', { visible: rows.length, total: allRows.size, selected: selected.size }) }}</span>
        <n-button size="tiny" :disabled="rows.length === 0 || operation !== ''"
          @click="setSelection(rows.map((row) => row.id), true)">{{ t('overview.selectFiltered') }}</n-button>
        <n-button size="tiny" :disabled="selected.size === 0 || operation !== ''" @click="selected = new Set()">{{ t('overview.clear') }}</n-button>
        <div class="ml-auto flex flex-wrap items-center gap-2">
          <n-button v-if="missingTags.length > 0" size="tiny" :loading="operation === 'tags'" :disabled="operation !== ''" @click="fetchTags">
            {{ t('overview.fetchTags', { count: Math.min(100, missingTags.length) }) }}
          </n-button>
          <n-button size="small" :disabled="selected.size === 0 || currentUid === undefined || operation !== ''" @click="confirmBatch('download')">
            {{ t('overview.download') }}
          </n-button>
          <n-button size="small" :disabled="selected.size === 0 || currentUid === undefined || operation !== ''" @click="confirmBatch('copy')">
            {{ t('overview.copy') }}
          </n-button>
        </div>
      </div>

      <div v-if="batchProgress !== ''" class="flex items-center gap-2 text-sm" role="status">
        {{ batchProgress }}
        <n-button v-if="operation === 'copy' || operation === 'download'" size="tiny" @click="batchStopped = true">{{ t('overview.stop') }}</n-button>
      </div>
      <details v-if="batchErrors.length > 0" class="text-sm">
        <summary class="cursor-pointer">{{ t('overview.failures') }}</summary>
        <ul class="max-h-40 overflow-auto">
          <li v-for="failure in batchErrors" :key="failure">{{ failure }}</li>
        </ul>
      </details>

      <n-empty v-if="rows.length === 0" class="my-10" :description="t('overview.noMatches')" />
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
            <tr v-for="row in visiblePage" :key="row.id" class="overview-rule">
              <td class="px-1 py-2">
                <n-checkbox :aria-label="row.title" :checked="selected.has(row.id)" :disabled="operation !== ''"
                  @update:checked="(checked) => setSelection([row.id], checked)" />
              </td>
              <td class="px-2 py-2 min-w-40">
                <n-button text type="primary" class="overview-title" @click="openComicDetail(row.id)">{{ row.title }}</n-button>
                <div class="opacity-70 text-xs">{{ row.author }} · JM{{ row.id }}</div>
              </td>
              <td class="px-2 py-2 min-w-25">
                <div v-for="{ uid, account: owner, entry, customTags } in row.memberships" :key="uid"
                  :title="customTags.join(' · ')" :class="entry?.confirmed ? '' : 'opacity-65'">
                  {{ accountLabel(owner, entry) }}
                </div>
              </td>
              <td class="px-2 py-2 min-w-25 break-words">{{ row.customTags.join(' · ') || '—' }}</td>
              <td class="px-2 py-2 min-w-20">
                {{ row.tags?.join(' · ') || (row.tags || !row.memberships.some((m) => m.entry) ? '—' : t('overview.tagsMissing')) }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <n-pagination v-if="rows.length > pageSize" v-model:page="page" :page-size="pageSize" :item-count="rows.length" />
    </template>
  </section>
</template>

<style scoped>
.overview-rule {
  border-bottom: 1px solid color-mix(in srgb, currentColor 16%, transparent);
}
.overview-title {
  white-space: normal;
  text-align: left;
  overflow-wrap: anywhere;
}
</style>
