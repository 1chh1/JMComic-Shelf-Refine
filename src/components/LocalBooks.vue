<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { NCheckbox } from 'naive-ui'
import { PhDotsThree, PhBookOpen } from '@phosphor-icons/vue'
import { PROTOCOL_BASE } from '../reader/protocol.ts'
import { useStore } from '../store.ts'
import { useI18n } from '../i18n.ts'
import { openComicDetail } from '../openComicDetail.ts'
import { openComicMenu } from './comicActions.ts'
import BookmarkBadge from './BookmarkBadge.vue'

interface Book { id: number; name: string; author: string; tags?: string[] }
const props = defineProps<{ active: boolean; books: Book[]; selected?: Set<number>; busy?: boolean }>()
const emit = defineEmits<{ select: [id: number, checked: boolean]; filter: [tag: string] }>()
const store = useStore()
const { t } = useI18n()
const cards = computed(() => store.comicLayout === 'grid')
const covers = shallowRef(new Map<number, string>())
const broken = ref(new Set<string>())
// Only consult the local archive when there are books to show. Never fetch missing images.
watch(() => props.active && props.books.length > 0, async (active, _, cleanup) => {
  if (!active) return
  let stale = false
  cleanup(() => { stale = true })
  try {
    const { epoch = '' } = await invoke<{ epoch?: string }>('get_favorites_overview')
    if (stale) return
    const ids = await invoke<number[]>('overview_cover_index', { epoch })
    if (stale) return
    covers.value = new Map(ids.map(id => [id, PROTOCOL_BASE + '/overview-cover/' + (epoch || 'initial') + '/' + id + '.jpg']))
    broken.value.clear()
  } catch {
    if (!stale) covers.value = new Map()
  }
}, { immediate: true })
function menu(event: MouseEvent, book: Book) {
  if (props.busy) return
  openComicMenu(event, {
    id: book.id, title: book.name, author: book.author,
    selected: props.selected?.has(book.id),
    select: props.selected ? () => emit('select', book.id, !props.selected?.has(book.id)) : undefined,
  })
}
</script>

<template>
  <div class="local-books" :class="{ tiles: cards }" :style="{ '--book-width': store.gridItemWidth + 'px' }">
    <article v-for="book in books" :key="book.id" class="book" :class="{ chosen: selected?.has(book.id) }"
      @contextmenu="menu($event, book)">
      <div class="jacket">
        <button type="button" :title="book.name" class="poster" :style="{ '--hue': (book.id * 47) % 360 }" @click="openComicDetail(book.id)">
          <img v-if="covers.has(book.id) && !broken.has(covers.get(book.id)!)" loading="lazy" :src="covers.get(book.id)" alt=""
            @error="broken.add(covers.get(book.id)!)" />
          <span v-else class="initials"><PhBookOpen :size="22" /><b v-if="cards" class="line-clamp-3">{{ book.name }}</b></span>
          <BookmarkBadge :id="book.id" />
        </button>
        <n-checkbox v-if="selected" class="tick" :disabled="busy" :checked="selected.has(book.id)" :aria-label="book.name"
          @update:checked="emit('select', book.id, $event)" />
      </div>
      <div class="caption">
        <div class="flex items-start gap-1">
          <button class="book-name line-clamp-2" :title="book.name" @click="openComicDetail(book.id)">{{ book.name || 'JM' + book.id }}</button>
          <button type="button" class="more" :title="t('interface.moreActions')" @click.stop="menu($event, book)"><PhDotsThree weight="bold" :size="19" /></button>
        </div>
        <div class="meta truncate">JM{{ book.id }} · {{ book.author || '—' }}</div>
        <div v-if="book.tags?.length" class="flex gap-1 flex-wrap mt-1">
          <button class="chip truncate" v-for="tag in book.tags" :key="tag" :title="tag" @click="emit('filter', tag)">{{ tag }}</button>
        </div>
      </div>
      <div class="operations">
        <slot :book="book" />
      </div>
    </article>
  </div>
</template>

<style scoped>
.local-books { padding: 4px; display: grid; gap: 8px; grid-template-columns: minmax(0,1fr); }
.tiles { grid-template-columns: repeat(auto-fill,minmax(min(100%,var(--book-width)),1fr)); gap: 22px 16px; }
.book { display: flex; min-width: 0; gap: 12px; align-items: center; border-bottom: 1px solid var(--shell-line); padding-bottom: 8px; }
.tiles .book { flex-direction: column; align-items: stretch; gap: 7px; border: 0; padding: 0; }
.jacket { position: relative; width: 60px; flex: none; aspect-ratio: 3/4; }
.tiles .jacket { width: 100%; }
button { cursor: pointer; border: 0; background: transparent; padding: 0; color: inherit; }
.poster { position: absolute; inset: 0; overflow: hidden; border-radius: 9px; background: var(--shell-side); }
.poster img { display: block; width: 100%; height: 100%; object-fit: cover; transition: transform .2s; }
.poster:hover img { transform: scale(1.045); }
.initials { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; padding: 12%; height: 100%;
  box-sizing: border-box; overflow-wrap: anywhere; color: white; background: linear-gradient(145deg,hsl(var(--hue) 29% 46%),hsl(var(--hue) 38% 22%)); }
.tick { position: absolute; top: 4px; right: 4px; padding: 3px; background: #16182088; border-radius: 6px; }
.chosen .poster { outline: 2px solid var(--shell-accent); outline-offset: 1px; }
.caption { min-width: 0; flex: 1; }
.book-name { text-align: left; overflow-wrap: anywhere; font-size: 15px; font-weight: 600; line-height: 1.45; flex: 1; min-width: 0; }
.meta, .more { color: var(--shell-dim); font-size: 12px; }
.book-name:hover, .more:hover { color: var(--shell-hot); }
.chip { border-radius: 7px; padding: 2px 7px; background: var(--shell-tint); color: var(--shell-hot); font-size: 12px; max-width: 100%; }
.operations { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; }
@media (max-width: 800px) { .local-books:not(.tiles) .operations { max-width: 112px; justify-content: end; } }
</style>
