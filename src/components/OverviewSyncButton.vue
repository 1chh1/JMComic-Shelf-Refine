<script setup lang="ts">
import { PhCloudArrowDown } from '@phosphor-icons/vue'
import { NButton, NIcon } from 'naive-ui'
import type { FavoriteFolderRespData } from '../bindings.ts'
import { useOverviewSync } from '../singleOverview.ts'
import { useI18n } from '../i18n.ts'

const props = defineProps<{
  comicId: number
  folder?: FavoriteFolderRespData
  overlay?: boolean
  disabled?: boolean
}>()
const { t } = useI18n()
const { syncing, syncOne } = useOverviewSync(() => props.comicId)
</script>

<template>
  <n-button
    class="single-overview"
    :class="{ 'on-cover': overlay, syncing }"
    :size="overlay ? 'tiny' : 'small'"
    :quaternary="!overlay"
    :loading="syncing"
    :disabled="disabled || syncing"
    :title="t('singleSync.sync')"
    :aria-label="t('singleSync.sync')"
    @click.stop="syncOne('sync', folder)">
    <template #icon>
      <n-icon :size="overlay ? 17 : 19"><PhCloudArrowDown weight="bold" /></n-icon>
    </template>
  </n-button>
</template>

<style>
.single-overview.on-cover {
  position: absolute;
  top: 4px;
  left: 4px;
  z-index: 5;
  background: #171717b8;
  border-radius: 5px;
  color: #fff;
  opacity: 0;
  transition:
    opacity 0.15s,
    background 0.15s;
}
.group:hover .single-overview.on-cover,
.single-overview.on-cover:focus-visible,
.single-overview.on-cover.syncing {
  opacity: 1;
}
.single-overview.on-cover:hover {
  background: var(--ui-primary, #d96200);
  color: var(--ui-on-primary, white);
}
</style>
