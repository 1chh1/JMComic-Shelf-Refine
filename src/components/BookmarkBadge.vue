<script setup lang="ts">
import { PhBookmarkSimple } from '@phosphor-icons/vue'
import { useBookmark } from '../bookmarks.ts'
const props = defineProps<{ id: number; favorite?: boolean; inline?: boolean }>()
const { state } = useBookmark(() => props.id, () => !!props.favorite)
</script>

<template>
  <span v-if="state.color" class="shelf-bookmark" :class="[state.color, { inline }]"
    :title="state.hint" role="img" :aria-label="state.hint">
    <PhBookmarkSimple :size="21" weight="fill" />
  </span>
</template>

<style scoped>
.shelf-bookmark { position: absolute; z-index: 3; bottom: 5px; right: 5px; display: inline-flex; align-items: center;
  justify-content: center; width: 23px; height: 25px; border-radius: 6px; background: #15151bce; box-shadow: 0 1px 3px #0003; }
.shelf-bookmark.inline { position: static; flex-shrink: 0; vertical-align: middle; margin-right: 4px; }
.orange { color: #ff922b; }
.blue { color: #60b3ff; }
.purple { color: #c192ff; }
</style>
