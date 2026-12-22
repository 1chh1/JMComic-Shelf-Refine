<script setup lang="ts">
import { computed, ref } from 'vue'
import { NButton, NModal } from 'naive-ui'
import type { Rect } from '../desktop/localShelf.ts'
import { useI18n } from '../i18n.ts'

const props = defineProps<{ url: string; busy: boolean }>()
const emit = defineEmits<{ cancel: []; save: [rect: Rect] }>()
const { t } = useI18n()
const image = ref<HTMLImageElement>()
const loaded = ref(false)
const failed = ref(false)
const rect = ref<Rect>()
const start = ref<{ id: number; x: number; y: number }>()
const style = computed(() => {
  const r = rect.value, el = image.value
  if (!r || !el) return {}
  return { left: r.x * 100 / el.naturalWidth + '%', top: r.y * 100 / el.naturalHeight + '%',
    width: r.width * 100 / el.naturalWidth + '%', height: r.height * 100 / el.naturalHeight + '%' }
})
function point(e: PointerEvent, el: HTMLImageElement) {
  const box = el.getBoundingClientRect()
  return { x: Math.round(Math.min(1, Math.max(0, (e.clientX - box.left) / box.width)) * el.naturalWidth),
    y: Math.round(Math.min(1, Math.max(0, (e.clientY - box.top) / box.height)) * el.naturalHeight) }
}
function down(e: PointerEvent) {
  const el = image.value
  if (e.button !== 0 || !loaded.value || !el || props.busy) return
  el.setPointerCapture(e.pointerId)
  start.value = { id: e.pointerId, ...point(e, el) }
  rect.value = undefined
}
function move(e: PointerEvent) {
  const a = start.value, el = image.value
  if (!a || !el || e.pointerId !== a.id) return
  const b = point(e, el)
  rect.value = { x: Math.min(a.x,b.x), y: Math.min(a.y,b.y), width: Math.abs(a.x-b.x), height: Math.abs(a.y-b.y) }
}
</script>

<template>
  <n-modal :show="true" :mask-closable="false" :close-on-esc="!busy" @esc="emit('cancel')">
    <div class="crop-box" role="dialog" :aria-label="t('shelf.crop')">
      <div>{{ t('shelf.cropHelp') }}</div>
      <div class="crop-image">
        <img ref="image" :src="url" draggable="false" @load="loaded = true" @error="failed = true"
          @pointerdown.prevent="down" @pointermove="move" @pointerup="move($event); start = undefined"
          @lostpointercapture="start = undefined" />
        <div v-if="rect" class="selection" :style="style" />
      </div>
      <span v-if="failed">{{ t('reader.imageFailed') }}</span>
      <div class="flex items-center gap-3">
        <span v-if="rect">{{ rect.width }} × {{ rect.height }} px</span>
        <n-button size="small" :disabled="busy" @click="emit('cancel')">{{ t('common.cancel') }}</n-button>
        <n-button type="primary" size="small" :loading="busy" :disabled="!rect?.width || !rect.height"
          @click="rect && emit('save', rect)">{{ t('shelf.copy') }}</n-button>
      </div>
    </div>
  </n-modal>
</template>
<style scoped>
.crop-box { display:flex; flex-direction:column; align-items:center; gap:12px; background:#202126; color:#eee; border-radius:10px; padding:16px; user-select:none; }
.crop-image { position:relative; overflow:hidden; }
.crop-image img { display:block; max-width:88vw; max-height:72vh; cursor:crosshair; touch-action:none; }
.selection { position:absolute; pointer-events:none; box-shadow:0 0 0 5000px #0009; outline:2px solid #ff8b29; }
</style>
