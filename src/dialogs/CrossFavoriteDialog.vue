<script setup lang="ts">
import FavoriteMeter from '../components/FavoriteMeter.vue'
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { NAlert, NButton, NModal, NRadio, useMessage } from 'naive-ui'
import { useI18n } from '../i18n'

interface Choice { uid: string; name: string; count: number | null; available: boolean; failed: boolean }
interface Options { accounts: Choice[]; owners: string[]; uncertain: string[]; hidden: boolean }
interface Result { current: boolean; added: boolean; hidden: boolean; localFailed: boolean }
const props = defineProps<{ comicId: number; title?: string }>()
const emit = defineEmits<{ close: []; saved: [current: boolean, uid: string, name: string] }>()
const { t } = useI18n()
const message = useMessage()
const model = ref<Options>()
const selected = ref('')
const loading = ref(false)
const adding = ref(false)
const error = ref('')
const choice = computed(() => model.value?.accounts.find(a => a.uid === selected.value && a.available))
const duplicate = computed(() => !!model.value?.owners.length || !!model.value?.uncertain.length)

async function load(refresh: boolean) {
  if (loading.value || adding.value) return
  loading.value = true
  error.value = ''
  try {
    model.value = await invoke<Options>('cross_favorite_options', { comicId: props.comicId, refresh })
    if (!choice.value) selected.value = ''
  } catch (e) { error.value = String(e) }
  finally { loading.value = false }
}
onMounted(() => load(false))

async function submit() {
  const account = choice.value
  if (!account || adding.value || loading.value) return
  adding.value = true
  error.value = ''
  try {
    const result = await invoke<Result>('cross_favorite_add', { comicId: props.comicId, accountUid: account.uid })
    if (result.localFailed) message.warning(t('cross.localFailed', { name: account.name }))
    else {
      message.success(t(result.added ? 'cross.added' : 'cross.already', { name: account.name }))
      if (result.hidden) message.info(t('singleSync.hidden'))
    }
    emit('saved', result.current, account.uid, account.name)
  } catch (e) { error.value = String(e) }
  finally { adding.value = false }
}
</script>

<template>
  <n-modal show preset="card" :title="t('cross.title')" style="width: min(490px, 94vw)"
    :mask-closable="!adding" :close-on-esc="!adding" :closable="!adding" @close="emit('close')"
    @update:show="v => { if (!v && !adding) emit('close') }">
    <div class="flex flex-col gap-3">
      <div class="book">JM{{ comicId }} · {{ title }}</div>
      <n-alert v-if="duplicate || model?.hidden" type="warning" :show-icon="false">
        <div v-if="model?.owners.length">{{ t('cross.owners', { names: model.owners.join('、') }) }}</div>
        <div v-if="model?.uncertain.length">{{ t('cross.uncertain', { names: model.uncertain.join('、') }) }}</div>
        <div v-if="model?.hidden">{{ t('singleSync.hidden') }}</div>
      </n-alert>
      <div class="text-xs opacity-75">{{ t('cross.hint') }}</div>
      <div class="choices">
        <div v-for="a in model?.accounts" :key="a.uid" class="profile-row"
          @click="a.available && !adding && !loading && (selected = a.uid)" :class="{ chosen: selected === a.uid, offline: !a.available }">
          <n-radio :checked="selected === a.uid" :disabled="!a.available || adding || loading"
            :aria-label="a.name" @update:checked="selected = a.uid" />
          <span class="flex-1 min-w-0">
            <strong>{{ a.name }}</strong>
            <span class="block text-xs opacity-65">UID {{ a.uid }} {{ !a.available ? t('cross.offline') : a.failed ? t('cross.failed') : '' }}</span>
          </span>
          <FavoriteMeter :count="a.count" />
        </div>
        <div v-if="model && !model.accounts.length">{{ t('cross.empty') }}</div>
      </div>
      <n-button size="small" :loading="loading" :disabled="adding" @click="load(true)">{{ t('cross.refresh') }}</n-button>
      <n-alert v-if="error" type="error">{{ error }}</n-alert>
    </div>
    <template #footer>
      <div class="flex justify-end gap-2">
        <n-button :disabled="adding" @click="emit('close')">{{ t('cross.cancel') }}</n-button>
        <n-button type="primary" :loading="adding" :disabled="!choice || loading" @click="submit">
          {{ t(duplicate ? 'cross.continue' : 'cross.submit') }}
        </n-button>
      </div>
    </template>
  </n-modal>
</template>

<style scoped>
.book { overflow-wrap: anywhere; max-height: 4.6em; overflow-y: auto; }
.choices { display: grid; gap: 7px; max-height: 36vh; overflow: auto; }
.profile-row { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border: 1px solid var(--shell-edge); background: var(--shell-side); border-radius: 11px; cursor: pointer; overflow-wrap: anywhere; }
.profile-row.chosen, .profile-row:not(.offline):hover { border-color: var(--shell-accent); background: var(--shell-tint); }
.offline { opacity: .6; cursor: default; }
strong { color: var(--shell-ink); }
</style>
