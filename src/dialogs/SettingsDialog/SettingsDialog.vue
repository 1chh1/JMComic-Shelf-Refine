<script setup lang="ts">
import { commands } from '../../bindings.ts'
import { ref } from 'vue'
import { useStore } from '../../store.ts'
import { NButton } from 'naive-ui'
import VectorSettings from '../../ai/VectorSettings.vue'
import AiSettings from '../../ai/AiSettings.vue'
import UtilityDrawer from '../../desktop/UtilityDrawer.vue'
import AccountSettings from './components/AccountSettings.vue'
import AuthorTransfer from '../../shared/AuthorTransfer.vue'
import DownloadSettings from './components/DownloadSettings.vue'
import NetworkSettings from './components/NetworkSettings.vue'
import ExportSettings from './components/ExportSettings.vue'
import StorageSettings from './components/StorageSettings.vue'
import InterfaceSettings from './components/InterfaceSettings.vue'
import { useI18n } from '../../i18n.ts'
import { showError } from '../../errors.ts'

const store = useStore()
const { t } = useI18n()

const showing = defineModel<boolean>('showing', { required: true })

const sections = ['account', 'downloadExport', 'network', 'storage', 'interface', 'ai', 'vectors'] as const
const currentTabName = ref<typeof sections[number]>('downloadExport')

defineExpose({ showVectors() { currentTabName.value = 'vectors'; showing.value = true }, showAI() { currentTabName.value = 'ai'; showing.value = true } })

/// 数据目录由后端解析后打开：前端的 appDataDir() 在某些版本上会少一层目录
async function showConfigInFileManager() {
  const result = await commands.showConfigDirInFileManager()
  if (result.status === 'error') {
    showError(result.error)
  }
}
</script>

<template>
  <UtilityDrawer v-if="store.config" v-model:showing="showing" wide :title="t('shell.settings')">
    <div class="settings-layout">
      <nav>
        <button v-for="section in sections" :key="section" :aria-pressed="section === currentTabName"
          @click="currentTabName = section">{{ t('settings.tab.' + section) }}</button>
      </nav>
      <section :key="currentTabName" class="settings-body">
        <h2>{{ t('settings.tab.' + currentTabName) }}</h2>
        <template v-if="currentTabName === 'account'">
          <AccountSettings :profile-mode="true" />
          <AuthorTransfer />
        </template>
        <template v-else-if="currentTabName === 'downloadExport'">
          <DownloadSettings />
          <div class="my-4 h-px w-full bg-gray-200" />
          <ExportSettings />
        </template>
        <NetworkSettings v-else-if="currentTabName === 'network'" />
        <StorageSettings v-else-if="currentTabName === 'storage'" />
        <InterfaceSettings v-else-if="currentTabName === 'interface'" class="interface-options" />
        <AiSettings v-else-if="currentTabName === 'ai'" />
        <VectorSettings v-else />
      </section>
    </div>
    <template #footer>
      <n-button size="small" @click="showConfigInFileManager">{{ t('settingsDialog.openConfigDir') }}</n-button>
    </template>
  </UtilityDrawer>
</template>

<style scoped>
.settings-layout { height: 100%; display: flex; }
nav { padding: 14px 10px; background: var(--shell-side); border-right: 1px solid var(--shell-line); flex: none; }
nav button { display: block; width: 100%; text-align: left; border: none; border-radius: 8px; padding: 10px 14px;
  font-size: 14px; color: var(--shell-ink); background: transparent; cursor: pointer; margin-bottom: 4px; }
nav button:hover { background: var(--shell-hover); }
nav button[aria-pressed=true] { background: var(--shell-tint); color: var(--shell-hot); font-weight: 600; }
.settings-body { flex: 1; min-width: 0; overflow: auto; padding: 18px 22px; }
.settings-body :deep(.interface-options > div) {
  flex-direction: row; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap;
  padding: 12px 0; margin: 0; border-bottom: 1px solid var(--shell-line);
}
.settings-body :deep(.interface-options .n-radio-group) { display: flex; gap: 8px; flex-wrap: wrap; }
.settings-body :deep(.interface-options .n-slider) { max-width: 320px; }
h2 { font-size: 17px; margin: 0 0 18px; }
@media(max-width: 720px) {
  .settings-layout { flex-direction: column; }
  nav { display: flex; flex-wrap: wrap; border-right: 0; padding: 7px; }
  nav button { width: auto; margin: 0; padding: 7px 10px; }
  .settings-body { padding: 14px; }
}
</style>
