<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NInput, NModal } from 'naive-ui'
import { PhClipboardText } from '@phosphor-icons/vue'
import { useI18n } from '../i18n'
import { useStore } from '../store'
import { sourceTitle } from './sourceTitle'
import { useSoutubot } from './soutubot'
defineProps<{busy:boolean}>()
const emit = defineEmits<{apply:[title:string,submit:boolean]}>()
const {t}=useI18n()
const store=useStore()
const launch=useSoutubot()
const visible=ref(false)
const raw=ref('')
const title=ref('')
const parsed=computed(()=>sourceTitle(raw.value))
let revision=0
function change(value:string) {
  revision++
  raw.value=value
  title.value=parsed.value.title
}
function close() {
  visible.value=false
  change('')
}
watch([()=>store.currentTabName,()=>store.userProfile?.uid],close)
async function paste() {
  visible.value=true
  const id=++revision
  try {
    const text=await navigator.clipboard.readText()
    if (id===revision && text.length<=2048) change(text)
  } catch { /* Ctrl+V remains available if clipboard permission is denied. */ }
}
function apply(submit:boolean) {
  if (!title.value.trim()) return
  emit('apply',title.value.trim(),submit)
  close()
}
</script>
<template>
  <n-button size="small" data-source="paste" :title="t('soutu.paste')" :aria-label="t('soutu.paste')" @click="paste">
    <template #icon><PhClipboardText /></template>
  </n-button>
  <n-modal :show="visible" preset="card" :title="t('soutu.paste')" :mask-closable="false"
    style="width:min(510px,92vw)" @update:show="v=>{if(!v) close()}">
    <div class="source-form">
      <label>{{ t('soutu.original') }}
        <n-input type="textarea" :rows="3" :maxlength="2048" :value="raw" @update:value="change" :placeholder="t('soutu.manual')" />
      </label>
      <label>{{ t('soutu.cleaned') }}
        <n-input v-model:value="title" clearable @update:value="revision++" @keydown.enter.prevent="!busy && apply(true)" />
      </label>
      <div class="actions">
        <n-button v-if="parsed.author" size="small" secondary @click="title=parsed.author">{{ t('soutu.author') }} · {{ parsed.author }}</n-button>
        <n-button size="small" quaternary :disabled="!raw.trim()" @click="title=raw.trim()">{{ t('soutu.restore') }}</n-button>
        <n-button size="small" quaternary :disabled="!raw.trim()" @click="title=parsed.title">{{ t('soutu.clean') }}</n-button>
      </div>
      <small>{{ t('soutu.hint') }}</small>
      <div class="actions">
        <n-button size="small" text @click="launch(true)">{{ t('soutu.browser') }} ↗</n-button>
        <n-button style="margin-left:auto" :disabled="busy || !title.trim()" @click="apply(false)">{{ t('soutu.fill') }}</n-button>
        <n-button type="primary" :disabled="busy || !title.trim()" @click="apply(true)">{{ t('soutu.search') }}</n-button>
      </div>
    </div>
  </n-modal>
</template>
<style scoped>
.source-form,.source-form label { display:grid;gap:10px;min-width:0 }
.source-form {gap:16px}
.actions {display:flex;align-items:center;gap:8px;flex-wrap:wrap}
.actions :deep(.n-button) {max-width:100%}
.actions :deep(.n-button__content) {overflow:hidden}
small {opacity:.75}
</style>
