<script setup lang="ts">
import { ref, watch } from 'vue'
import { useStore } from '../store.ts'
import type { CurrentTabName } from '../types.ts'

// Keep the pane and its scroll container alive after the first visit. The
// original lazy panes must not start disk scans just because the shell mounted.
const props = defineProps<{ name: CurrentTabName; lazy?: boolean }>()
const store = useStore()
const visited = ref(!props.lazy)
watch(() => store.currentTabName, name => {
  if (name === props.name) visited.value = true
}, { immediate: true })
</script>

<template>
  <section v-if="visited" v-show="store.currentTabName === name" :data-page="name" class="shell-page">
    <slot />
  </section>
</template>

<style scoped>
.shell-page {
  min-width: 0;
  height: 100%;
  overflow: auto;
  overscroll-behavior: contain;
}
</style>
