<script setup lang="ts">
import { PhSquaresFour, PhList } from '@phosphor-icons/vue'
import { useStore } from '../store.ts'
import { useI18n } from '../i18n.ts'
const store = useStore()
const { t } = useI18n()
const views = [
  { key: 'grid', icon: PhSquaresFour, label: 'interface.layoutGrid' },
  { key: 'list', icon: PhList, label: 'interface.layoutList' },
] as const
</script>

<template>
  <div class="browse-layout">
    <button v-for="view in views" :key="view.key" type="button" :title="t(view.label)" :aria-label="t(view.label)"
      :aria-pressed="store.comicLayout === view.key" @click="store.setComicLayout(view.key)">
      <component :is="view.icon" :size="18" weight="bold" />
    </button>
  </div>
</template>

<style scoped>
.browse-layout { margin-left: auto; flex: none; display: flex; background: var(--shell-hover); border-radius: 9px; padding: 3px; }
button { display: grid; place-items: center; width: 31px; height: 26px; border: none; border-radius: 6px;
  color: var(--shell-dim); background: transparent; cursor: pointer; }
button:hover { color: var(--shell-ink); }
button[aria-pressed=true] { background: var(--shell-canvas); color: var(--shell-hot); box-shadow: 0 1px 3px #0002; }
</style>
