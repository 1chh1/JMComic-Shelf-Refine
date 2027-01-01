<script setup lang="ts">
import { t } from '../i18n'
import { ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { library, save, unique, validate, type Library } from './tagLibrary'

const busy = ref(false)
const only = ref(false)
const notice = ref('')
const preview = shallowRef<{ before: Library; tags: string[]; options: string[]; replace: boolean }>()
const checked = ref<string[]>([])
const confirmLoss = ref(false)
async function pick(action: 'export' | 'merge' | 'replace') {
  busy.value = true
  notice.value = ''
  confirmLoss.value = false
  const before = library.value
  try {
    const data =
      action === 'export'
        ? { format: 'jmcomic-shelf.search-tags', version: 1, tags: before.tags, blocked: before.blocked }
        : null
    const file = await invoke<Library | null>('search_tag_file', { data })
    if (!file) return
    if (data) {
      notice.value = t('advanced.exported')
      return
    }
    const incoming = validate({ ...file, recent: [] })
    const replace = action === 'replace'
    const options = only.value
      ? before.blocked
      : replace
        ? incoming.blocked
        : unique([...before.blocked, ...incoming.blocked])
    const tags = unique([...(replace ? [] : before.tags), ...incoming.tags])
    preview.value = { before, tags, options, replace }
    checked.value = [...options]
  } catch (e) {
    notice.value = String(e)
  } finally {
    busy.value = false
  }
}
function commit() {
  const plan = preview.value
  if (!plan) return
  if (plan.before !== library.value) {
    notice.value = t('advanced.changed')
    preview.value = undefined
    return
  }
  if (plan.replace && !confirmLoss.value) {
    confirmLoss.value = true
    return
  }
  try {
    save({ tags: plan.tags, blocked: checked.value, recent: plan.replace ? [] : plan.before.recent })
    notice.value = t('advanced.imported')
    preview.value = undefined
  } catch (e) {
    notice.value = String(e)
  }
}
</script>
<template>
  <details>
    <summary>{{ t('advanced.manage') }}</summary>
    <template v-if="preview">
      <p>
        {{ preview.replace ? t('advanced.replace') : t('advanced.merge') }}{{ t('advanced.after') }}
        {{ preview.tags.length }} {{ t('advanced.amountLong') }} {{ checked.length }} / 10
      </p>
      <template v-if="preview.options.length > 10">
        <p>{{ t('advanced.choose') }}</p>
        <label v-for="tag in preview.options" :key="tag">
          <input v-model="checked" type="checkbox" :value="tag" />
          {{ tag }}
        </label>
      </template>
      <p v-if="preview.replace" role="alert">
        {{ t('advanced.loss') }}{{ only ? t('advanced.keep') : t('advanced.overwrite') }}。
      </p>
      <button @click="preview = undefined">{{ t('advanced.cancel') }}</button>
      <button :disabled="checked.length > 10" @click="commit">
        {{ confirmLoss ? t('advanced.confirmLoss') : t('advanced.confirm') }}
      </button>
    </template>
    <template v-else>
      <p>{{ t('advanced.hint') }}</p>
      <button :disabled="busy" @click="pick('export')">{{ t('advanced.exportFile') }}</button>
      <label>
        <input v-model="only" type="checkbox" :disabled="busy" />
        {{ t('advanced.only') }}
      </label>
      <button :disabled="busy" @click="pick('merge')">{{ t('advanced.mergeFile') }}</button>
      <button :disabled="busy" @click="pick('replace')">{{ t('advanced.replaceFile') }}</button>
    </template>
    <p v-if="notice" role="status">{{ notice }}</p>
  </details>
</template>
