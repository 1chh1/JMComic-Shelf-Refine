<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { NButton, NSwitch } from 'naive-ui'
import { useI18n } from '../i18n'
import { clean, presets, save, settings } from './config'
import { credential, errorName, transport } from './transport'
const { t } = useI18n()
const draft = ref(clean(settings.value))
const profile = computed(() => draft.value.profiles[draft.value.provider]!)
const secret = ref('')
const saved = ref(false)
const models = ref<string[]>([])
const busy = ref('')
const notice = ref('')
const failed = ref(false)
let request: ReturnType<typeof transport> | undefined
watch(() => [draft.value.provider,profile.value.base], async (_, __, cleanup) => {
  secret.value = ''
  saved.value = false
  models.value = []
  notice.value = ''
  let stale = false
  cleanup(() => { stale = true })
  if (!profile.value.base) return
  try {
    const found = await credential(profile.value.base)
    if (!stale) saved.value = found
  } catch { /* incomplete address while editing */ }
}, { immediate:true, flush:'sync' })
onBeforeUnmount(() => { request?.cancel(); secret.value = '' })
// Editing a preset address switches to Custom. The preset and its credential stay bound to their original host.
function changeAddress(event: Event) {
  const base = (event.target as HTMLInputElement).value
  if (presets[draft.value.provider]?.[1]) {
    const model = profile.value.model
    draft.value.provider = presets.length - 1
    profile.value.model = model
  }
  profile.value.base = base
}
async function run(kind: string) {
  if (busy.value) return
  busy.value = kind
  notice.value = ''
  failed.value = false
  try {
    const config = clean(draft.value)
    const { base,model } = config.profiles[config.provider]!
    if (kind === 'forget') {
      await credential(base,'')
      saved.value = false
      secret.value = ''
      notice.value = t('ai.forgot')
      return
    }
    if (kind === 'save' && !config.enabled && !secret.value.trim()) {
      save(config)
      notice.value = t('ai.saved')
      return
    }
    if (kind !== 'models' && !model) throw Error('modelError')
    if (!base) throw Error('address')
    saved.value = await credential(base,secret.value.trim() || undefined)
    secret.value = ''
    if (!saved.value) throw Error('noKey')
    if (kind === 'save') {
      save(config)
      draft.value = clean(config)
      notice.value = t('ai.saved')
      return
    }
    request = transport(config)
    if (kind === 'models') {
      models.value = await request.models()
      notice.value = t('ai.found',{n:models.value.length})
    } else {
      const result = await request.ask('Reply only with OK.', 'Connection test')
      notice.value = t('ai.connected') + (result.tokens ? ' · ' + result.tokens + ' tokens' : '')
    }
  } catch (error) {
    failed.value = true
    notice.value = t('ai.' + errorName(error))
  } finally { request = undefined; busy.value = '' }
}
</script>

<template>
  <fieldset class="ai-form" :disabled="!!busy">
    <div class="line"><strong>{{ t('ai.enable') }}</strong><n-switch v-model:value="draft.enabled" :disabled="!!busy" /></div>
    <label>{{ t('ai.provider') }}
      <select v-model.number="draft.provider" data-ai="provider">
        <option v-for="([name], i) in presets" :key="name" :value="i">{{ name === 'Custom' ? t('ai.custom') : name }}</option>
      </select>
    </label>
    <label>Base URL
      <input :value="profile.base" @input="changeAddress" :title="t('online.addressHint')" placeholder="https://…/v1" maxlength="512" />
    </label>
    <label>API Key
      <input v-model="secret" type="password" maxlength="2048" autocomplete="new-password" spellcheck="false"
        :placeholder="saved ? t('ai.keySaved') : t('ai.keyHint')" />
    </label>
    <div class="line">
      <small>{{ t('ai.vaultHint') }}</small>
      <n-button v-if="saved" size="tiny" :disabled="!!busy" @click="run('forget')">{{ t('ai.forget') }}</n-button>
    </div>
    <label>{{ t('ai.model') }}
      <input v-model="profile.model" data-ai="model" maxlength="200" list="ai-models" :placeholder="t('ai.modelHint')" />
      <datalist id="ai-models"><option v-for="m in models" :key="m" :value="m" /></datalist>
    </label>
    <select v-if="models.length" v-model="profile.model" :aria-label="t('ai.model')">
      <option v-for="m in models" :key="m" :value="m">{{ m }}</option>
    </select>
    <div class="buttons">
      <n-button size="small" :disabled="!!busy" :loading="busy === 'models'" @click="run('models')">{{ t('ai.models') }}</n-button>
      <n-button size="small" :disabled="!!busy" :loading="busy === 'test'" @click="run('test')">{{ t('ai.test') }}</n-button>
      <small>{{ t('ai.testHint') }}</small>
    </div>
    <div class="limits">
      <label>{{ t('ai.limit') }}<input v-model.number="draft.limit" type="number" min="5" max="60" /></label>
      <label>{{ t('ai.maxTokens') }}<input v-model.number="draft.maxTokens" type="number" min="128" max="8192" /></label>
      <label>{{ t('ai.seconds') }}<input v-model.number="draft.timeout" type="number" min="10" max="180" /></label>
    </div>
    <strong>{{ t('ai.share') }}</strong>
    <small>{{ t('ai.privacy') }}</small>
    <div class="buttons">
      <label v-for="key in (['alias','tags','notes'] as const)" :key="key" class="check">
        <input v-model="draft[key]" type="checkbox" />{{ t('ai.'+key) }}
      </label>
    </div>
    <div class="line">
      <span role="status" :class="{failed}">{{ notice }}</span>
      <n-button type="primary" data-ai="save" :disabled="!!busy" @click="run('save')">{{ t('ai.save') }}</n-button>
    </div>
  </fieldset>
</template>

<style scoped>
.ai-form { display:grid; gap:13px; border:0; padding:0; margin:0; min-width:0; }
label { display:grid; gap:5px; font-weight:500; min-width:0; }
.line,.buttons,.check { display:flex; align-items:center; gap:10px; }
.line { justify-content:space-between; }
.buttons { flex-wrap:wrap; }
.limits { display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); gap:10px; }
select,input:not([type=checkbox]) { border:1px solid var(--shell-edge); background:var(--shell-side); color:var(--shell-ink);
  padding:8px 10px; border-radius:8px; width:100%; box-sizing:border-box; min-width:0; font:inherit; }
input { accent-color:var(--shell-accent); }
input:focus,select:focus { outline:1px solid var(--shell-accent); }
small { color:var(--shell-dim); font-size:12px; line-height:1.6; }
[role=status] { color:var(--shell-hot); overflow-wrap:anywhere; }
.failed { color:#da5d52; }
</style>
