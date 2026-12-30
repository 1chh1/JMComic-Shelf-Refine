<script setup lang="ts">
import { PhMagnifyingGlass } from '@phosphor-icons/vue'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { NButton, NDropdown, NEmpty, NInput, NModal, NPagination, useDialog, useMessage } from 'naive-ui'
import { useI18n } from '../i18n.ts'
import { galleryUrl, shelf, useLibraryRefresh, type Photo, type Rect } from '../desktop/localShelf.ts'
import { openComicDetail } from '../openComicDetail.ts'
import CropCopy from '../components/CropCopy.vue'

const props = defineProps<{ active: boolean }>()
const { t } = useI18n()
const message = useMessage()
const dialog = useDialog()
const items = ref<Photo[]>([])
const query = ref('')
const page = ref(1)
const size = 40
const busy = ref(false)
const selected = ref<Photo>()
const cropping = ref(false)
const confirming = ref(false)
const zoom = ref(1)
const viewport = ref<HTMLElement>()
const grid = ref<HTMLElement>()
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  return q ? items.value.filter(v => [v.comicTitle, v.chapterTitle, 'JM' + v.comicId].join(' ').toLowerCase().includes(q)) : items.value
})
const displayed = computed(() => filtered.value.slice((page.value - 1) * size, page.value * size))
const position = computed(() => filtered.value.findIndex(v => v.id === selected.value?.id))
const options = computed(() => [{ key: 'zip', label: t('shelf.zip') }, { key: 'folder', label: t('shelf.folder') }])
let request = 0
async function refresh() {
  const ticket = ++request
  try {
    const data = await shelf.gallery()
    if (request !== ticket) return
    items.value = data
    page.value = Math.min(page.value, Math.max(1, Math.ceil(filtered.value.length / size)))
    if (selected.value && position.value < 0) close()
  } catch (error) { message.error(String(error)); return false }
}
defineExpose({ refresh: () => !busy.value && !selected.value ? refresh() : false })
useLibraryRefresh(() => props.active, () => { if (!busy.value && !selected.value) void refresh() })
watch(query, () => { page.value = 1; grid.value?.scrollTo(0, 0) })
watch(page, () => grid.value?.scrollTo(0, 0))
watch(() => props.active, active => { if (!active) close() })
async function task(work: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  try { await work() } catch (error) { message.error(String(error)) } finally { busy.value = false }
}
function open(item: Photo) {
  selected.value = item
  page.value = Math.floor(Math.max(0, position.value) / size) + 1
  zoom.value = 1
  void nextTick(() => viewport.value?.scrollTo(0, 0))
}
function close() { selected.value = undefined; cropping.value = false; zoom.value = 1 }
function step(offset: number) {
  if (busy.value || cropping.value || confirming.value) return
  const next = filtered.value[position.value + offset]
  if (next) open(next)
}
function key(e: KeyboardEvent) {
  if (!selected.value || cropping.value || confirming.value || busy.value) return
  if (e.key === 'ArrowLeft') step(-1)
  if (e.key === 'ArrowRight') step(1)
}
onMounted(() => window.addEventListener('keydown', key))
onBeforeUnmount(() => window.removeEventListener('keydown', key))
async function wheel(event: WheelEvent) {
  if (!event.ctrlKey || !viewport.value) return
  event.preventDefault()
  const el = viewport.value
  const box = el.getBoundingClientRect()
  const x = event.clientX - box.left, y = event.clientY - box.top
  const px = (el.scrollLeft + x) / el.scrollWidth, py = (el.scrollTop + y) / el.scrollHeight
  zoom.value = Math.max(1, Math.min(6, zoom.value * (event.deltaY < 0 ? 1.25 : 0.8)))
  await nextTick()
  el.scrollTo(el.scrollWidth * px - x, el.scrollHeight * py - y)
}
let pan: { id: number; x: number; y: number } | undefined
function down(e: PointerEvent) {
  const el = viewport.value
  if (!el || zoom.value <= 1 || e.button !== 0) return
  el.setPointerCapture(e.pointerId)
  pan = { id: e.pointerId, x: el.scrollLeft + e.clientX, y: el.scrollTop + e.clientY }
}
function move(e: PointerEvent) {
  if (pan?.id === e.pointerId) viewport.value?.scrollTo(pan.x - e.clientX, pan.y - e.clientY)
}
function remove(item: Photo) {
  confirming.value = true
  dialog.warning({
    title: t('shelf.delete'), content: t('shelf.deleteHint'),
    positiveText: t('shelf.delete'), negativeText: t('common.cancel'),
    onAfterLeave: () => { confirming.value = false },
    onPositiveClick: () => task(async () => {
      const pos = position.value
      await shelf.deleteImage(item.id)
      items.value = items.value.filter(v => v.id !== item.id)
      const next = filtered.value[pos] ?? filtered.value[pos - 1]
      if (next) open(next)
      else { close(); page.value = 1 }
    }),
  })
}
function crop(rect: Rect) {
  const item = selected.value
  if (!item) return
  void task(async () => {
    const result = await shelf.crop(item.id, rect)
    items.value = [result.item, ...items.value]
    cropping.value = false
    open(result.item)
    message.success(t('shelf.copied'))
  })
}
function backup(kind: string) {
  void task(async () => {
    if (kind === 'export') {
      if (await shelf.exportGallery()) message.success(t('shelf.saved'))
    } else {
      const data = await shelf.importGallery(kind === 'folder')
      if (!data) return
      query.value = ''
      page.value = 1
      await refresh()
      message.success(t('shelf.summary', { total: data.total, n: data.added, skipped: data.total - data.added }))
    }
  })
}
function save(item: Photo) {
  void task(async () => { if (await shelf.saveImage(item.id)) message.success(t('shelf.saved')) })
}
async function source(item: Photo) {
  close()
  await openComicDetail(item.comicId)
}
function label(item: Photo) {
  return (item.chapterTitle || '#' + (item.chapterIndex + 1)) + ' · ' + t('shelf.number', { n: item.pageIndex + 1 })
}
</script>
<template>
  <section class="h-full flex flex-col min-h-0 box-border gap-2 px-3 py-2">
    <div class="resource-tools">
      <n-input v-model:value="query" size="small" class="flex-1 min-w-40" clearable :placeholder="t('shelf.findImage')">
        <template #prefix><PhMagnifyingGlass /></template>
      </n-input>
      <n-button size="small" :disabled="busy" @click="refresh">{{ t('shelf.refresh') }}</n-button>
      <n-dropdown trigger="click" :options="options" @select="backup">
        <n-button size="small" :loading="busy">{{ t('shelf.importGallery') }} ▾</n-button>
      </n-dropdown>
      <n-button size="small" :disabled="busy || !items.length" @click="backup('export')">{{ t('shelf.exportGallery') }}</n-button>
    </div>
    <div class="text-xs opacity-75">{{ t('shelf.galleryHint', { n: filtered.length }) }}</div>
    <div ref="grid" class="flex-1 overflow-auto min-h-0">
      <n-empty v-if="!displayed.length" class="mt-12" :description="query ? t('shelf.none') : t('shelf.emptyGallery')" />
      <div class="photos">
        <button v-for="item in displayed" :key="item.id" class="photo" :title="item.comicTitle + ' · ' + label(item)" @click="open(item)">
          <img :src="galleryUrl(item, true)" loading="lazy" :alt="label(item)" />
          <strong class="block truncate mt-1">{{ item.comicTitle }}</strong>
          <span class="block text-xs truncate opacity-75">{{ item.cropOf ? t('shelf.cropped') + ' · ' : '' }}{{ label(item) }}</span>
        </button>
      </div>
    </div>
    <n-pagination v-if="filtered.length > size" v-model:page="page" :item-count="filtered.length" :page-size="size" />
    <n-modal :show="!!selected" :mask-closable="false" :close-on-esc="!busy && !cropping && !confirming" @esc="close">
      <section v-if="selected" class="viewer" role="dialog" :aria-label="t('shelf.gallery')">
        <div class="flex gap-2 items-center">
          <n-button size="small" :disabled="busy || position <= 0" @click="step(-1)">←</n-button>
          <span>{{ position + 1 }} / {{ filtered.length }}</span>
          <n-button size="small" :disabled="busy || position >= filtered.length - 1" @click="step(1)">→</n-button>
          <strong class="flex-1 truncate">{{ selected.comicTitle }}</strong>
          <n-button size="small" :disabled="busy" @click="close">{{ t('shelf.close') }}</n-button>
        </div>
        <div ref="viewport" class="stage" :style="{ cursor: zoom > 1 ? 'grab' : 'default' }" @wheel="wheel"
          @pointerdown="down" @pointermove="move" @lostpointercapture="pan = undefined">
          <img :key="selected.id" :src="galleryUrl(selected)" :alt="label(selected)" draggable="false"
            @error="message.error(t('reader.imageFailed'))"
            :style="{ width: zoom * 100 + '%', height: zoom * 100 + '%' }" />
        </div>
        <div class="flex items-center flex-wrap gap-2">
          <div class="flex-1 truncate text-xs" :title="label(selected)">
            {{ label(selected) }} · {{ selected.width }} × {{ selected.height }}
            <div v-if="selected.owners.length" class="truncate opacity-75">UID {{ selected.owners.join(' · ') }}</div>
          </div>
          <n-button size="small" :title="t('shelf.zoom')" @click="zoom = 1">{{ Math.round(zoom * 100) }}%</n-button>
          <n-button size="small" :disabled="busy || !selected.comicId" @click="source(selected)">{{ t('shelf.source') }}</n-button>
          <n-button size="small" :disabled="busy" @click="save(selected)">{{ t('shelf.save') }}</n-button>
          <n-button size="small" :disabled="busy" @click="cropping = true">{{ t('shelf.crop') }}</n-button>
          <n-button size="small" type="error" secondary :disabled="busy" @click="remove(selected)">{{ t('shelf.delete') }}</n-button>
        </div>
      </section>
    </n-modal>
    <CropCopy v-if="cropping && selected" :url="galleryUrl(selected)" :busy="busy" @cancel="cropping = false" @save="crop" />
  </section>
</template>
<style scoped>
.photos { display:grid; grid-template-columns:repeat(auto-fill,minmax(166px,1fr)); gap:22px 17px; padding:3px; }
.photo { border:0; padding:0; text-align:left; color:inherit; font:inherit; background:none; min-width:0; cursor:pointer; }
.photo:hover { color:var(--shell-hot); }
.photo img { display:block; width:100%; aspect-ratio:3/4; object-fit:contain; background:var(--shell-side); border-radius:10px; box-shadow:0 2px 6px #0002; transition:transform .18s; }
.photo:hover img { transform:translateY(-2px); }
.photo strong { font-size:15px; margin-top:8px; }
.viewer { width:94vw; height:94vh; display:flex; flex-direction:column; background:var(--shell-canvas); color:var(--shell-ink); padding:16px; box-sizing:border-box; gap:8px; border-radius:14px; }
.stage { flex:1; min-height:0; overflow:auto; background:#121315; user-select:none; }
.stage img { display:block; object-fit:contain; max-width:none; max-height:none; }
</style>
