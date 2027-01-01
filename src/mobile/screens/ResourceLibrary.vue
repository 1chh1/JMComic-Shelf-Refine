<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { t } from '../../i18n.ts'
import { useMessage } from 'naive-ui'
import { shelf, galleryUrl, type Book, type Photo } from '../../shared/localShelf.ts'
import { coverThumbUrl, PROTOCOL_BASE } from '../../reader/protocol.ts'
import { getProgress } from '../../reader/progress.ts'
import { useStore } from '../../store.ts'
import { useOverlayLayer, type DetailTarget } from '../useNavStack.ts'
import { resources, libraryRevision, saveToAlbum, type LocalBook } from '../resources.ts'

const props = defineProps<{ tab: string; active?: boolean }>()
const emit = defineEmits<{ detail: [target: DetailTarget] }>()
const store = useStore()
const message = useMessage()
const books = ref<LocalBook[]>([])
const photos = ref<Photo[]>([])
const temp = ref<Book[]>([])
const selected = ref<number[]>([])
const query = ref('')
const sort = ref('最近下载')
const loading = ref(false)
const error = ref('')
const skipped = ref(0)
const expanded = ref(0)
const busy = ref(false)
const viewer = ref(false)
const position = ref(0)
const photo = computed(() => photos.value[position.value])
const zoom = ref(1)
const imageHost = ref<HTMLElement>()
const hasSource = computed(() => Number.isSafeInteger(photo.value?.comicId) && photo.value.comicId > 0)
let resume: { id: string; top: number; left: number } | undefined
let imageOffset: typeof resume
const confirm = ref(false)
const question = ref('')
useOverlayLayer(viewer)
useOverlayLayer(confirm)
let action: () => Promise<unknown>
let version = 0
async function refresh(force = false) {
  const current = ++version
  loading.value = props.tab === '画廊' ? !photos.value.length : props.tab !== '本地漫画' || !books.value.length
  error.value = ''
  try {
    if (props.tab === '本地漫画') {
      const data = await resources.list(force)
      if (current === version) {
        books.value = data.rows
        skipped.value = data.skipped
      }
    } else if (props.tab === '临时收藏') {
      const data = await shelf.books()
      if (current === version) temp.value = data
    } else if (props.tab === '画廊') {
      const data = await shelf.gallery()
      if (current !== version) return
      const id = viewer.value ? photo.value?.id : props.active ? resume?.id : undefined
      photos.value = data
      if (id) {
        // The reader can add, replace or delete an image while detail is open.
        const index = data.findIndex(item => item.id === id)
        if (resume) imageOffset = resume
        resume = undefined
        if (index < 0) {
          viewer.value = false
          imageOffset = undefined
        } else {
          position.value = index
          viewer.value = true
        }
      }
    }
  } catch (e) {
    if (current === version) {
      if (props.active) resume = undefined
      error.value = String(e)
    }
  } finally {
    if (current === version) loading.value = false
  }
}
watch(
  () => props.tab,
  () => {
    query.value = ''
    selected.value = []
    expanded.value = 0
    void refresh()
  },
  { immediate: true },
)
watch(libraryRevision, () => refresh())
watch(() => props.active, active => {
  if (active && resume) void refresh()
})
onBeforeUnmount(() => { version++ })
watch(query, () => {
  selected.value = []
})
function matches(id: number, name: string, author: string) {
  return (id + ' ' + name + ' ' + author).toLowerCase().includes(query.value.trim().toLowerCase())
}
const visible = computed(() => {
  const rows = books.value.filter(({ comic: c }) => matches(c.id, c.name, c.author.join(' ')))
  if (sort.value === '标题') rows.sort((a, b) => a.comic.name.localeCompare(b.comic.name))
  if (sort.value === '占用空间') rows.sort((a, b) => b.bytes - a.bytes)
  if (sort.value === '最近阅读')
    rows.sort((a, b) => (getProgress(b.comic.id)?.updatedAt ?? 0) - (getProgress(a.comic.id)?.updatedAt ?? 0))
  return rows
})
const filtered = computed(() => temp.value.filter((b) => matches(b.id, b.name, b.author)))
function size(n: number) {
  return n < 1048576 ? Math.ceil(n / 1024) + ' KB' : (n / 1048576).toFixed(1) + ' MB'
}
function ask(text: string, fn: () => Promise<unknown>) {
  question.value = text
  action = fn
  confirm.value = true
}
async function accept() {
  if (busy.value) return
  busy.value = true
  confirm.value = false
  try {
    await action()
    selected.value = []
    viewer.value = false
    libraryRevision.value++
    message.success('操作完成')
  } catch (e) {
    message.error(String(e))
    void refresh()
  } finally {
    busy.value = false
  }
}
function forget(ids: number[]) {
  ask('移除 ' + ids.length + ' 本临时收藏？服务器收藏和下载不变。', () => shelf.remove(ids))
}
function erase(book: LocalBook, id?: number) {
  const name = book.comic.chapterInfos.find((c) => c.chapterId === id)?.chapterTitle
  ask(
    '删除《' +
      book.comic.name +
      '》' +
      (id ? '的「' + name + '」' : '的全部托管下载和缓存') +
      '？文件无法恢复。画廊、历史和收藏不变。',
    () => resources.remove(book.comic.id, id),
  )
}
function part(book: LocalBook, id: number) {
  return book.parts.find((p) => p.id === id)
}
function read(book: LocalBook, index?: number) {
  const comic = book.comic
  const previous = getProgress(comic.id)?.chapter ?? 0
  const ready = (i: number) => !!part(book, comic.chapterInfos[i]?.chapterId ?? 0)?.ready
  if (index === undefined && !ready(previous)) {
    index = comic.chapterInfos.findIndex((_, i) => ready(i))
    if (index < 0) return
    if (getProgress(comic.id)) message.info('上次章节未下载，打开首个可读章节')
  }
  const chapterInfos = comic.chapterInfos.map((c, i) => ({ ...c, isDownloaded: ready(i) }))
  void store.openReader({ comic: { ...comic, chapterInfos }, chapterIndex: index, offline: true })
}
function show(i: number) {
  if (i < 0 || i >= photos.value.length) return
  resume = imageOffset = undefined
  zoom.value = 1
  position.value = i
  viewer.value = true
}
async function openSource() {
  const item = photo.value
  if (!props.active || !viewer.value || !hasSource.value || confirm.value || busy.value) return
  resume = { id: item.id, top: imageHost.value?.scrollTop ?? 0, left: imageHost.value?.scrollLeft ?? 0 }
  viewer.value = false
  await nextTick()
  if (props.active && resume?.id === item.id)
    emit('detail', { comicId: item.comicId, title: item.comicTitle, fromGallery: true })
}
function restoreOffset() {
  if (imageOffset && imageOffset.id === photo.value?.id) {
    imageHost.value?.scrollTo(imageOffset.left, imageOffset.top)
    imageOffset = undefined
  }
}
let x = 0,
  y = 0
function start(e: TouchEvent) {
  x = e.touches[0]?.clientX ?? 0
  y = e.touches[0]?.clientY ?? 0
}
function end(e: TouchEvent) {
  const dx = (e.changedTouches[0]?.clientX ?? 0) - x
  if (zoom.value === 1 && Math.abs(dx) > 50 && Math.abs(dx) > Math.abs((e.changedTouches[0]?.clientY ?? 0) - y))
    show(position.value + (dx < 0 ? 1 : -1))
}
async function album(item: Photo) {
  try {
    await saveToAlbum(galleryUrl(item), 'JM' + item.comicId + '-' + item.chapterId + '-' + (item.pageIndex + 1))
    message.success('已保存至系统相册')
  } catch (e) {
    message.error(String(e))
  }
}
function discard(item: Photo) {
  ask('仅删除应用内画廊的这张原图？漫画文件和系统相册不变。', () => shelf.deleteImage(item.id))
}
</script>

<template>
  <div class="library">
    <div class="line">
      <input v-if="tab !== '画廊'" v-model="query" type="search" placeholder="搜索标题、作者或编号" />
      <span v-else>应用内原图 · {{ photos.length }} 张</span>
      <select v-if="tab === '本地漫画'" v-model="sort">
        <option v-for="s in ['最近下载', '最近阅读', '标题', '占用空间']" :key="s">{{ s }}</option>
      </select>
      <button @click="refresh(true)">刷新</button>
    </div>
    <p v-if="loading">正在读取本机数据…</p>
    <p v-else-if="error" class="danger">{{ error }}</p>
    <template v-else-if="tab === '本地漫画'">
      <p>
        共 {{ books.length }} 本 · {{ size(books.reduce((n, b) => n + b.bytes, 0)) }} · 私有目录「漫画下载」
        <br />
        卸载或清除数据会丢失下载、画廊和临时收藏。旧下载仅供阅读。
      </p>
      <p v-if="skipped" class="danger">{{ skipped }} 份元数据异常，已保留原文件。</p>
      <p v-if="!visible.length" class="blank">{{ query ? '没有匹配的漫画' : '暂无下载，在作品详情选择下载' }}</p>
      <article v-for="b in visible" :key="b.comic.id">
        <div class="line">
          <img class="cover" loading="lazy" :src="PROTOCOL_BASE + '/offline-cover/' + b.comic.id" alt="无封面" />
          <div class="body">
            <strong>{{ b.comic.name }}</strong>
            <p>{{ b.comic.author.join('、') || '未知作者' }}</p>
            <p>
              {{ b.parts.filter((p) => p.ready).length }} / {{ b.comic.chapterInfos.length }} 章可读 ·
              {{ size(b.bytes) }}
            </p>
            <button class="primary" :disabled="!b.parts.some((p) => p.ready)" @click="read(b)">继续阅读</button>
            <button @click="expanded = expanded === b.comic.id ? 0 : b.comic.id">
              {{ expanded === b.comic.id ? '收起' : '章节与管理' }}
            </button>
          </div>
        </div>
        <div v-if="expanded === b.comic.id" class="parts">
          <div v-for="(c, i) in b.comic.chapterInfos" :key="c.chapterId" class="line">
            <button class="body" :disabled="!part(b, c.chapterId)?.ready" @click="read(b, i)">
              {{ c.chapterTitle }} ·
              {{
                part(b, c.chapterId)?.ready
                  ? '离线阅读'
                  : part(b, c.chapterId)?.partial
                    ? '下载缓存'
                    : part(b, c.chapterId)
                      ? '文件不完整'
                      : '未下载'
              }}
            </button>
            <button v-if="part(b, c.chapterId)?.managed" class="danger" @click="erase(b, c.chapterId)">删除</button>
          </div>
          <button v-if="b.parts.every((p) => p.managed)" class="danger" @click="erase(b)">删除本地漫画</button>
        </div>
      </article>
    </template>
    <template v-else-if="tab === '临时收藏'">
      <div class="line">
        <p>本机共享 · {{ temp.length }} 本</p>
        <button class="danger" :disabled="!selected.length" @click="forget([...selected])">
          移除所选 ({{ selected.length }})
        </button>
      </div>
      <p v-if="!filtered.length" class="blank">{{ query ? '没有匹配结果' : '在作品详情点「加入临时收藏」' }}</p>
      <article v-for="b in filtered" :key="b.id" class="line">
        <input v-model="selected" type="checkbox" :value="b.id" :aria-label="'选择' + b.name" />
        <img class="cover" loading="lazy" :src="coverThumbUrl(b.id)" alt="" />
        <button class="body" @click="emit('detail', { comicId: b.id, title: b.name })">
          <strong>{{ b.name }}</strong>
          <small>{{ b.author }} · JM{{ b.id }}</small>
        </button>
        <button class="danger" @click="forget([b.id])">移除</button>
      </article>
    </template>
    <template v-else>
      <p v-if="!photos.length" class="blank">
        阅读时长按图片，保存原图到应用内画廊。
        <br />
        可在「我的」开启长按保存。
      </p>
      <div class="grid">
        <button v-for="(pic, i) in photos" :key="pic.id" @click="show(i)">
          <img loading="lazy" :src="galleryUrl(pic, true)" :alt="pic.comicTitle" />
        </button>
      </div>
    </template>
    <Teleport to="body">
      <section v-if="viewer && photo" class="viewer">
        <div class="line">
          <button @click="viewer = false">返回</button>
          <span>{{ position + 1 }} / {{ photos.length }} · {{ photo.comicTitle }}</span>
        </div>
        <div
          :key="photo.id"
          ref="imageHost"
          class="image"
          @touchstart.passive="start"
          @touchend.passive="end"
          @dblclick="zoom = zoom === 1 ? 2 : 1">
          <img @load="restoreOffset" :src="galleryUrl(photo)" :style="{ width: zoom * 100 + '%' }" alt="原图无法读取" />
        </div>
        <div class="line origin">
          <span>{{ photo.chapterTitle || '#' + (photo.chapterIndex + 1) }}</span>
          <small>{{ t('shelf.number', { n: photo.pageIndex + 1 }) }}</small>
          <button :disabled="!hasSource || busy" @click="openSource">{{ t(hasSource ? 'shelf.source' : 'shelf.noSource') }}</button>
        </div>
        <div class="line">
          <button @click="show(position - 1)">上一张</button>
          <button @click="zoom = zoom === 3 ? 1 : zoom + 1">{{ zoom }}×</button>
          <button @click="show(position + 1)">下一张</button>
          <button @click="album(photo)">存相册</button>
          <button class="danger" @click="discard(photo)">删除</button>
        </div>
      </section>
      <div v-if="confirm" class="mask" @click.self="confirm = false">
        <article role="dialog">
          <strong>{{ question }}</strong>
          <div class="line">
            <button @click="confirm = false">取消</button>
            <button class="danger" :disabled="busy" @click="accept">确认操作</button>
          </div>
        </article>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.library {
  display: grid;
  gap: 10px;
  font-size: 14px;
  grid-template-columns: minmax(0, 1fr);
}
.line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}
article {
  background: var(--m-page, white);
  border-radius: 14px;
  padding: 12px;
  overflow-wrap: anywhere;
  color: var(--m-ink, #302937);
}
p,
small {
  display: block;
  color: var(--m-muted, #817886);
  font-size: 12px;
  margin: 5px 0;
  line-height: 1.6;
}
button,
select,
input[type='search'] {
  background: var(--m-panel, #f5f1f5);
  border: 0;
  border-radius: 10px;
  padding: 9px;
  color: var(--m-ink, #55485e);
  font-size: 13px;
  min-height: 38px;
}
input[type='search'] {
  flex: 1;
  min-width: 0;
  background: var(--m-page, white);
}
input[type='checkbox'] {
  width: 20px;
  height: 20px;
  accent-color: var(--ui-accent, #cf526c);
}
button:disabled {
  opacity: 0.5;
}
.danger {
  color: var(--ui-danger, #c3384f);
}
.primary {
  background: var(--ui-primary, #cf526c);
  color: var(--ui-on-primary, white);
  margin-right: 5px;
}
.cover {
  width: 23%;
  aspect-ratio: 3/4;
  object-fit: cover;
  border-radius: 9px;
  background: var(--m-panel, #eee);
}
.body {
  flex: 1;
  min-width: 0;
  text-align: left;
  overflow-wrap: anywhere;
  background: none;
}
.blank {
  text-align: center;
  padding: 55px 0;
}
.parts {
  margin-top: 10px;
  border-top: 1px solid var(--m-line, #eee);
}
.parts > .line {
  margin: 5px 0;
}
.grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 5px;
}
.grid button {
  padding: 0;
  overflow: hidden;
}
.grid img {
  display: block;
  width: 100%;
  aspect-ratio: 3/4;
  object-fit: cover;
}
.viewer,
.mask {
  position: fixed;
  inset: 0;
  z-index: 3000;
  background: #111;
  color: white;
  display: flex;
  flex-direction: column;
  padding: calc(12px + env(safe-area-inset-top)) 8px calc(12px + env(safe-area-inset-bottom));
  gap: 10px;
}
.viewer span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.viewer button {
  padding: 7px;
  white-space: nowrap;
}
.origin {
  color: #ddd;
  font-size: 13px;
}
.origin small {
  color: inherit;
  white-space: nowrap;
  margin-right: auto;
}
.origin button {
  background: #ffcfac;
  color: #47230e;
}
.image {
  flex: 1;
  min-height: 0;
  overflow: auto;
  overscroll-behavior: contain;
  display: flex;
  flex-direction: column;
}
.image img {
  max-width: none;
  flex: none;
  margin: auto 0;
}
.mask {
  z-index: 3100;
  background: #0008;
  justify-content: center;
  align-items: center;
}
.mask article {
  width: min(90vw, 340px);
  padding: 22px;
  line-height: 1.6;
}
.mask .line {
  margin-top: 18px;
}
</style>
