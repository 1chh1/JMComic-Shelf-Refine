<script setup lang="ts">
import { ref } from 'vue'
import { NModal } from 'naive-ui'
import { PhX, PhArrowsOutSimple, PhArrowsInSimple } from '@phosphor-icons/vue'
import { useI18n } from '../i18n.ts'
const showing = defineModel<boolean>('showing', { required: true })
defineProps<{ title: string; wide?: boolean }>()
const { t } = useI18n()
const expanded = ref(false)
</script>

<template>
  <n-modal v-model:show="showing" @after-leave="expanded = false">
    <!-- vueuc's focus trap identifies the modal content by its DIV root. -->
    <div class="utility-drawer" :class="{ wide, expanded }" role="dialog" aria-modal="true" :aria-label="title">
      <header>
        <strong>{{ title }}</strong>
        <button :title="t(expanded ? 'resource.collapse' : 'resource.expand')" :aria-expanded="expanded" @click="expanded = !expanded">
          <PhArrowsInSimple v-if="expanded" /><PhArrowsOutSimple v-else />
        </button>
        <button :title="t('shelf.close')" @click="showing = false"><PhX /></button>
      </header>
      <div class="utility-body"><slot /></div>
      <div v-if="$slots.footer" class="utility-footer"><slot name="footer" /></div>
    </div>
  </n-modal>
</template>

<style scoped>
.utility-drawer { position: fixed; top: 0; right: 0; height: 100vh; width: min(500px,100vw);
  display: flex; flex-direction: column; background: var(--shell-canvas); color: var(--shell-ink); box-shadow: var(--shell-shadow); }
.utility-drawer.wide { width: min(820px,100vw); }
.utility-drawer.expanded { width: 100vw; }
header, .utility-footer { display: flex; align-items: center; gap: 6px; padding: 14px 20px; }
header { border-bottom: 1px solid var(--shell-line); }
strong { margin-right: auto; font-size: 18px; }
button { cursor: pointer; border: none; display: grid; place-items: center; color: var(--shell-dim); background: none; height: 32px; width: 32px; border-radius: 8px; font-size: 19px; }
button:hover { background: var(--shell-hover); color: var(--shell-ink); }
.utility-body { min-height: 0; flex: 1; overflow: auto; }
.utility-footer { border-top: 1px solid var(--shell-line); justify-content: flex-end; }
</style>
