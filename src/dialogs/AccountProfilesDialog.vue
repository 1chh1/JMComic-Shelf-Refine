<script setup lang="ts">
import { ref } from 'vue'
import { NButton, NModal, NSpin, useMessage } from 'naive-ui'
import { invoke } from '@tauri-apps/api/core'
import { useI18n } from '../i18n.ts'

interface ProfileList {
  currentId: string
  suggestedLogin: boolean
  profiles: { id: string; username: string; running: boolean }[]
}

type ProfileAction = { type: 'add' } | { type: 'open' | 'switch'; id: string }

const showing = defineModel<boolean>('showing', { required: true })
const props = defineProps<{ saveConfig: () => Promise<boolean> }>()
const emit = defineEmits<{ login: [] }>()
const { t } = useI18n()
const message = useMessage()
const list = ref<ProfileList>()
const loading = ref(false)
const action = ref<ProfileAction>()
const loadError = ref('')

async function loadAccounts() {
  return invoke<ProfileList>('get_account_profiles')
}

async function refresh() {
  loading.value = true
  loadError.value = ''
  try {
    list.value = await loadAccounts()
  } catch (error) {
    loadError.value = String(error)
  } finally {
    loading.value = false
  }
}

async function openAccount(next: ProfileAction) {
  if (action.value !== undefined) return
  action.value = next
  try {
    if (next.type === 'switch' && !(await props.saveConfig())) return
    const loginHere = await invoke<boolean>('open_account_profile', { action: next })
    showing.value = false
    if (loginHere) emit('login')
  } catch (error) {
    message.error(`${t('accountProfiles.openFailed')}。${String(error)}`)
  } finally {
    action.value = undefined
  }
}
</script>

<template>
  <n-modal
    v-model:show="showing"
    preset="card"
    :title="t('accountProfiles.title')"
    :style="{ width: 'min(640px, calc(100vw - 32px))' }"
    @after-enter="refresh">
    <n-spin :show="loading">
      <div v-if="loadError !== ''" role="alert">{{ t('accountProfiles.loadFailed') }}。{{ loadError }}</div>
      <div v-else-if="list !== undefined" class="max-h-65vh overflow-auto">
        <div v-if="list.profiles.length === 0" class="text-sm opacity-70">{{ t('accountProfiles.empty') }}</div>
        <div v-for="profile in list.profiles" :key="profile.id" class="flex items-center gap-3 py-2">
          <div class="min-w-0 flex-1">
            <div class="truncate font-medium" :title="profile.username">{{ profile.username }}</div>
            <div v-if="profile.id === list.currentId" class="text-xs opacity-70">{{ t('accountProfiles.current') }}</div>
            <div v-else-if="profile.running" class="text-xs opacity-70">{{ t('accountProfiles.running') }}</div>
          </div>
          <template v-if="profile.id !== list.currentId">
            <n-button
              size="small"
              :loading="action?.type === 'switch' && action.id === profile.id"
              :disabled="action !== undefined"
              @click="openAccount({ type: 'switch', id: profile.id })">
              {{ t('accountProfiles.switchTo') }}
            </n-button>
            <n-button
              size="small"
              :loading="action?.type === 'open' && action.id === profile.id"
              :disabled="action !== undefined"
              @click="openAccount({ type: 'open', id: profile.id })">
              {{ t(profile.running ? 'accountProfiles.focus' : 'accountProfiles.openWindow') }}
            </n-button>
          </template>
        </div>
      </div>
    </n-spin>
    <template #footer>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <span v-if="list?.profiles.some((profile) => profile.id !== list?.currentId)" class="text-xs opacity-70">
          {{ t('accountProfiles.switchCloses') }}
        </span>
        <n-button
          class="ml-auto"
          type="primary"
          size="small"
          :loading="action?.type === 'add'"
          :disabled="loading || action !== undefined"
          @click="openAccount({ type: 'add' })">
          {{ t('accountProfiles.add') }}
        </n-button>
      </div>
    </template>
  </n-modal>
</template>
