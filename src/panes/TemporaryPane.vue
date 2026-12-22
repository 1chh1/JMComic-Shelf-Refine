<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NCheckbox, NDropdown, NEmpty, NInput, NPagination, useDialog, useMessage } from 'naive-ui'
import { shelf, useLibraryRefresh, type Book, type ExportSource } from '../desktop/localShelf.ts'
import { useI18n } from '../i18n.ts'
import { useStore } from '../store.ts'
import { openComicDetail } from '../openComicDetail.ts'
const props = defineProps<{ active: boolean }>()
const { t } = useI18n()
const store = useStore()
const message = useMessage()
const dialog = useDialog()
const books = ref<Book[]>([])
const selected = ref(new Set<number>())
const query = ref('')
const page = ref(1)
const busy = ref(false)
const pageSize = 40
const rows = computed(() => {
  const q = query.value.trim().toLowerCase()
  return q ? books.value.filter(v => [v.name, v.author, 'JM' + v.id].join(' ').toLowerCase().includes(q)) : books.value
})
const shown = computed(() => rows.value.slice((page.value - 1) * pageSize, page.value * pageSize))
const all = computed(() => shown.value.length > 0 && shown.value.every(v => selected.value.has(v.id)))
const list = ref<HTMLElement>()
const options = computed(() => [
  { key: 'temp', label: t('shelf.exportTemp') },
  { key: 'group', label: t('shelf.exportGroup') },
  { type: 'divider', key: 'divider' },
  { key: 'favorites', label: t('shelf.exportIndex'), disabled: !store.userProfile },
  { key: 'tags', label: t('shelf.exportTags') },
])
watch(page, () => list.value?.scrollTo(0, 0))
watch(query, () => { page.value = 1; selected.value.clear(); list.value?.scrollTo(0, 0) })
let request = 0
async function refresh() {
  const ticket = ++request
  try {
    const data = await shelf.books()
    if (ticket !== request) return
    books.value = data
    selected.value = new Set(data.filter(v => selected.value.has(v.id)).map(v => v.id))
    page.value = Math.min(page.value, Math.max(1, Math.ceil(rows.value.length / pageSize)))
  } catch (err) { message.error(String(err)) }
}
useLibraryRefresh(() => props.active, () => { if (!busy.value) void refresh() })
async function task(work: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  try { await work() } catch (err) { message.error(String(err)) } finally { busy.value = false }
}
function toggle(items: Book[], checked: boolean) {
  for (const item of items) {
    if (checked) selected.value.add(item.id)
    else selected.value.delete(item.id)
  }
}
function remove(ids: number[]) {
  if (!ids.length || busy.value) return
  dialog.warning({
    title: t('shelf.remove'), content: t('shelf.removeConfirm', { n: ids.length }),
    positiveText: t('shelf.remove'), negativeText: t('common.cancel'),
    onPositiveClick: () => task(async () => {
      const n = await shelf.remove(ids)
      message.success(t('shelf.removed', { n }))
      await refresh()
    }),
  })
}
function preview() {
  void task(async () => {
    const data = await shelf.preview()
    if (!data) return
    const n = data.comics.length
    const summary = t('shelf.summary', { total: data.total, n, skipped: data.total - n })
    if (!n) { message.info(summary); return }
    dialog.info({
      title: t('shelf.importTemp'),
      content: summary + ' ' + (data.groups ? t('shelf.groupsHint') : t('shelf.mergeHint')),
      positiveText: t('shelf.merge'), negativeText: t('common.cancel'),
      onPositiveClick: () => task(async () => {
        const count = await shelf.merge(data.comics)
        query.value = ''
        await refresh()
        message.success(t('shelf.merged', { n: count }))
      }),
    })
  })
}
function exportFile(key: ExportSource) {
  void task(async () => { if (await shelf.export(key)) message.success(t('shelf.saved')) })
}
</script>
<template>
  <section class="h-full flex flex-col min-h-0 box-border gap-2 px-3 py-2">
    <div class="flex items-center gap-2 flex-wrap">
      <n-input v-model:value="query" size="small" class="flex-1 min-w-40" clearable :placeholder="t('shelf.search')" />
      <n-button size="small" :disabled="busy" @click="refresh">{{ t('shelf.refresh') }}</n-button>
      <n-button size="small" :loading="busy" @click="preview">{{ t('shelf.importTemp') }}</n-button>
      <n-dropdown trigger="click" :options="options" @select="exportFile">
        <n-button size="small" :disabled="busy">{{ t('shelf.compat') }} ▾</n-button>
      </n-dropdown>
    </div>
    <div class="text-xs opacity-75">{{ t('shelf.tempHint') }}</div>
    <div class="flex items-center gap-2 flex-wrap">
      <n-checkbox :checked="all" :indeterminate="!all && shown.some(v => selected.has(v.id))"
        :disabled="!shown.length" @update:checked="toggle(shown, $event)">{{ t('shelf.page') }}</n-checkbox>
      <n-button size="tiny" :disabled="!rows.length" @click="toggle(rows, true)">{{ t('shelf.all') }}</n-button>
      <n-button size="tiny" :disabled="!selected.size" @click="selected.clear()">{{ t('shelf.clear') }}</n-button>
      <span class="text-xs opacity-75">{{ t('shelf.count', { n: rows.length, selected: selected.size }) }}</span>
      <n-button class="ml-auto" type="error" secondary size="small" :disabled="!selected.size || busy"
        @click="remove([...selected])">{{ t('shelf.batch') }}</n-button>
    </div>
    <div ref="list" class="flex-1 overflow-auto min-h-0">
      <n-empty v-if="!shown.length" class="mt-12" :description="query ? t('shelf.none') : t('shelf.emptyTemp')" />
      <div v-for="book in shown" :key="book.id" class="book flex gap-3 items-center px-2 py-2 hover:bg-gray-1">
        <n-checkbox :checked="selected.has(book.id)" :aria-label="book.name" @update:checked="toggle([book], $event)" />
        <button class="book-name" :title="book.name" @click="openComicDetail(book.id)">
          <span class="block truncate font-medium">{{ book.name || 'JM' + book.id }}</span>
          <span class="block text-xs truncate opacity-70">JM{{ book.id }} {{ book.author }}</span>
        </button>
        <n-button size="small" :loading="store.isOpeningReader({ comicId: book.id })"
          @click="store.openReader({ comicId: book.id })">{{ t('comic.read') }}</n-button>
        <n-button size="small" quaternary type="error" :disabled="busy" @click="remove([book.id])">{{ t('shelf.remove') }}</n-button>
      </div>
    </div>
    <n-pagination v-if="rows.length > pageSize" v-model:page="page" :item-count="rows.length" :page-size="pageSize" />
  </section>
</template>
<style scoped>
.book { border-bottom:1px solid #8882; }
.book-name { font:inherit; color:inherit; cursor:pointer; text-align:left; background:none; border:none; flex:1; min-width:0; }
.book-name:hover { color:#ff7a00; }
</style>
