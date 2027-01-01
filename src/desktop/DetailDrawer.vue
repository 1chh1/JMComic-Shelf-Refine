<script setup lang="ts">
import { discover } from '../search/tagLibrary'
import { watch, computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import type { Comic } from '../bindings.ts'
import { PhArrowLeft, PhArrowsInSimple, PhArrowsOutSimple, PhX } from '@phosphor-icons/vue'
import { NButton, NSpin } from 'naive-ui'
import { useStore } from '../store.ts'
import { useI18n } from '../i18n.ts'
import { openComicDetail } from '../openComicDetail.ts'
import ChapterPane from '../panes/ChapterPane/ChapterPane.vue'

defineProps<{ personal?: { alias: string; description: string; customTags: string[] } }>()
defineEmits<{ edit: [id: number] }>()
const store = useStore()
watch(() => store.pickedComic?.tags, discover, { immediate: true })
const { t } = useI18n()
const expanded = ref(false)
const panel = ref<HTMLElement>()
const origin = document.activeElement
const trail = shallowRef<Comic[]>([])
function related(id: number) {
  const comic = store.pickedComic
  if (!comic || comic.id === id || !Number.isSafeInteger(id) || id < 1) return
  trail.value = [...trail.value, comic]
  void openComicDetail(id)
}
function back() {
  const previous = trail.value[trail.value.length - 1]
  if (!previous) return store.closeDetail()
  trail.value = trail.value.slice(0, -1)
  store.pickComic(previous)
}
const reading = computed(() => !!(store.readerTarget || store.novelReaderTarget))
function onKey(event: KeyboardEvent) {
  // Capture before the reader handles Escape. An event closes only the top layer.
  if (event.key !== 'Escape' || event.isComposing || event.defaultPrevented || reading.value) return
  if (document.querySelector('.n-dropdown-menu, .n-modal, .n-dialog, .n-drawer, .n-base-select-menu, [role="alertdialog"]')) return
  event.preventDefault()
  back()
}
onMounted(() => {
  panel.value?.focus({ preventScroll: true })
  window.addEventListener('keydown', onKey, true)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey, true)
  if (origin instanceof HTMLElement && origin.isConnected) origin.focus({ preventScroll: true })
})
</script>

<template>
  <div class="detail-layer" :inert="reading" @click.self="store.closeDetail()">
    <aside ref="panel" tabindex="-1" class="detail-drawer" :class="{ expanded }"
      role="dialog" aria-modal="true" aria-labelledby="detail-heading">
      <header>
        <button v-if="trail.length" data-action="previous" :title="t('detail.previous')" @click="back"><PhArrowLeft /></button>
        <h2 id="detail-heading">{{ t(store.pickedNovel ? 'detail.novel' : 'detail.comic') }}</h2>
        <span v-if="store.pickedNovel">N{{ store.pickedNovel.id }}</span>
        <span v-else>JM{{ store.detailRequest?.id ?? store.pickedComic?.id }}</span>
        <button class="expand" :title="t(expanded ? 'detail.reduce' : 'detail.expand')" :aria-pressed="expanded"
          @click="expanded = !expanded"><PhArrowsInSimple v-if="expanded" /><PhArrowsOutSimple v-else /></button>
        <button data-action="back" :title="t('detail.close')" :aria-label="t('detail.close')" @click="store.closeDetail()"><PhX /></button>
      </header>
      <div v-if="store.detailRequest" class="detail-status" role="status">
        <template v-if="store.detailRequest.failed">
          {{ t('detail.error') }}
          <n-button @click="openComicDetail(store.detailRequest.id)">{{ t('novel.retry') }}</n-button>
        </template>
        <template v-else><n-spin :size="24" />{{ t('detail.loading') }}</template>
      </div>
      <ChapterPane v-else class="detail-body" @related="related" :personal="personal" @edit="id => $emit('edit', id)" />
    </aside>
  </div>
</template>

<style scoped>
.detail-layer {
  position: fixed; inset: 0; z-index: 40; display: flex; justify-content: flex-end;
  background: #10132057; overscroll-behavior: contain;
}
.detail-drawer {
  display: flex; flex-direction: column; width: clamp(520px, 43vw, 640px);
  background: var(--shell-canvas); color: var(--shell-ink); box-shadow: -10px 0 42px #10132026;
  border-left: 1px solid var(--shell-line); outline: none; box-sizing: border-box;
}
@media (prefers-reduced-motion: no-preference) {
  .detail-drawer { animation: enter-detail .18s ease-out; }
}
@keyframes enter-detail { from { transform: translateX(28px); } }
@media (max-width: 959px) { .detail-drawer { width: 80%; } }
@media (max-width: 719px) { .detail-drawer { width: 100%; } }
.detail-drawer.expanded { width: 100%; }
header { flex: none; display: flex; align-items: center; gap: 8px; height: 58px; padding: 0 16px 0 23px; border-bottom: 1px solid var(--shell-line); }
h2 { font-size: 18px; font-weight: 600; margin: 0; }
header span { color: var(--shell-dim); font-size: 12px; }
header button {
  cursor: pointer; border: 0; border-radius: 7px; background: none; color: inherit;
  font-size: 19px; height: 32px; width: 32px; display: grid; place-items: center;
}
header button:hover { background: var(--shell-hover); }
.expand { margin-left: auto; }
.detail-body { flex: 1; min-height: 0; padding: 10px 12px; overflow: auto; overscroll-behavior: contain; }
.detail-status { display: flex; justify-content: center; align-items: center; gap: 12px; flex: 1; color: var(--shell-dim); }
</style>
