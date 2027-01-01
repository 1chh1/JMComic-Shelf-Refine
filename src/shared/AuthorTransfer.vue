<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { useStore } from '../store'
import { t } from '../i18n'
import { useAuthorFollowing } from './useAuthorFollowing'
import { createAuthorTransfer } from './authorTransfer'

const store = useStore()
const following = useAuthorFollowing()
const { preview, warning, busy, error, result, start, confirm, cancel } = createAuthorTransfer(
  () => store.userProfile?.uid,
  (uid, request) => invoke('author_transfer', { uid, request }),
  () => following.refresh(),
)
</script>

<template>
  <details class="author-transfer">
    <summary>{{ t('authorTransfer.title') }}</summary>
    <p v-if="!store.userProfile">{{ t('authorTransfer.login') }}</p>
    <template v-else>
      <p>{{ t('authorTransfer.scope') }} · {{ store.userProfile.username }} (UID {{ store.userProfile.uid }})</p>
      <template v-if="preview">
        <strong>{{ t('authorTransfer.' + preview.mode) }}</strong>
        <p>{{ t('authorTransfer.summary', { count: preview.count, duplicates: preview.duplicates,
          added: preview.added, overlap: preview.overlap, existing: preview.existing,
          removed: preview.removed, total: preview.total }) }}</p>
        <p v-if="preview.mode === 'merge'">{{ t('authorTransfer.keep') }}</p>
        <p v-else class="danger" role="alert">{{ t(warning ? 'authorTransfer.final' : 'authorTransfer.loss') }}</p>
        <div class="actions">
          <button type="button" :disabled="busy" @click="cancel">{{ t('authorTransfer.cancel') }}</button>
          <button type="button" :disabled="busy" :class="{ danger: warning }" @click="confirm">
            {{ t(warning ? 'authorTransfer.overwrite' : preview.mode === 'merge' ? 'authorTransfer.confirm' : 'authorTransfer.next') }}
          </button>
        </div>
      </template>
      <template v-else>
        <p>{{ t('authorTransfer.hint') }}</p>
        <div class="actions">
          <button type="button" :disabled="busy" @click="start('export')">{{ t('authorTransfer.export') }}</button>
          <button type="button" :disabled="busy" @click="start('merge')">{{ t('authorTransfer.merge') }}</button>
          <button type="button" class="danger" :disabled="busy" @click="start('replace')">{{ t('authorTransfer.replace') }}</button>
        </div>
      </template>
      <p v-if="busy" role="status">{{ t('authorTransfer.wait') }}</p>
      <p v-else-if="result" role="status">{{ t(result.action === 'export' ? 'authorTransfer.saved' : 'authorTransfer.done', { total: result.total }) }}</p>
      <p v-if="error" class="danger" role="alert">{{ error }}</p>
    </template>
  </details>
</template>

<style scoped>
.author-transfer { margin: 14px 0; padding: 0 12px; border: 1px solid color-mix(in srgb, currentColor 20%, transparent); border-radius: 10px; font-size: 14px; overflow-wrap: anywhere; }
summary { cursor: pointer; font-weight: 600; padding: 12px 0; }
p { margin: 0 0 10px; line-height: 1.65; }
.actions { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 12px; }
.actions button { border: 1px solid currentColor; border-radius: 8px; padding: 8px 12px; min-height: 42px; background: transparent; color: inherit; cursor: pointer; white-space: normal; }
.actions button:disabled { opacity: .5; cursor: wait; }
.actions button:hover:enabled { background: color-mix(in srgb, currentColor 8%, transparent); }
.author-transfer .danger { color: var(--ui-danger, var(--shell-hot, #b24918)); font-weight: 600; }
</style>
