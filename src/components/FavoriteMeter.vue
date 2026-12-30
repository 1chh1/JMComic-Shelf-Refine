<script setup lang="ts">
import { useI18n } from '../i18n.ts'
defineProps<{ count?: number | null }>()
const { t } = useI18n()
</script>

<template>
  <span class="capacity" :title="t('libraryUI.capacity')">
    <span>{{ count ?? '—' }} / 2000</span>
    <span class="track" aria-hidden="true">
      <span v-if="count != null" :style="{ width: Math.min(100, count / 20) + '%',
        background: count >= 2000 ? '#df595e' : count > 1600 ? 'var(--shell-accent)' : '#35ac85' }" />
    </span>
  </span>
</template>

<style scoped>
.capacity { display: grid; gap: 6px; min-width: 100px; text-align: right; font-size: 13px; font-variant-numeric: tabular-nums; }
.track { display: flex; height: 5px; border-radius: 8px; background: var(--shell-line); overflow: hidden; }
</style>
