<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, reactive, ref, shallowRef, watch } from 'vue'
import { NButton, NSwitch, useDialog } from 'naive-ui'
import { useI18n } from '../i18n'
import { defaults, preferences, saveVectors, validate, vectorKey, embedding, fields,
  status, type Status, type Plan, plan, build, job, pause, removeIndex, vectorError } from './vectors'
const { t } = useI18n()
const dialog = useDialog()
const draft = reactive({...preferences.value,fields:[...preferences.value.fields]})
const secret = ref('')
const hasKey = ref(false)
const info = shallowRef<Status>()
const preview = shallowRef<Plan>()
const busy = ref(false)
const cost = computed(() => {
  const amount = (preview.value?.tokens || 0) * draft.price / 1e6
  return amount > 0 && amount < 0.0001 ? '< ¥0.0001' : '≈ ¥' + amount.toFixed(4)
})
const disabled = computed(()=>busy.value || job.running)
const notice = ref('')
const feedback = ref('')
const dirty = computed(()=>{
  try { return !!secret.value || JSON.stringify(validate(draft)) !== JSON.stringify(validate(preferences.value)) }
  catch { return true }
})
let probe: ReturnType<typeof embedding> | undefined
let version = 0
async function inspect() {
  const id = ++version
  info.value = undefined
  hasKey.value = false
  try {
    const options = validate(draft)
    const [key,result] = await Promise.all([vectorKey(options.base).catch(()=>false),status(options)])
    if (id===version) {hasKey.value=key; info.value=result}
  } catch { if (id===version) feedback.value = t('vec.index') }
}
watch(()=>draft.base,()=>{secret.value='';hasKey.value=false})
watch(draft,()=>{preview.value=undefined;feedback.value=notice.value='';version++},{flush:'sync'})
watch(()=>job.revision,()=>void inspect())
onMounted(inspect)
onBeforeUnmount(()=>{version++;probe?.cancel(); secret.value=''})
function useDefault() {
  Object.assign(draft,{...defaults,fields:[...defaults.fields]})
}
async function action(kind:'save'|'forget'|'test'|'update'|'rebuild'|'delete') {
  if (disabled.value) return
  busy.value=true
  feedback.value=notice.value=''
  preview.value=undefined
  try {
    if (kind==='delete') {
      await removeIndex()
      job.message=''
      notice.value=t('vec.deleted')
      await inspect()
      return
    }
    const options = validate(draft)
    if (kind==='forget') {
      await vectorKey(options.base,'')
      secret.value=''
      hasKey.value=false
      notice.value=t('ai.forgot')
      return
    }
    if (kind==='save') {
      if (secret.value.trim()) hasKey.value = await vectorKey(options.base,secret.value.trim())
      secret.value=''
      saveVectors(options)
      Object.assign(draft,options)
      await inspect()
      notice.value=t('ai.saved')
    } else if (kind==='test') {
      probe=embedding(options)
      const result = await probe.embed(['连接测试'])
      notice.value=t('ai.connected')+' · '+result.vectors[0].length+'D'
    } else {
      preview.value=await plan(options,kind==='rebuild')
      info.value=preview.value.state
    }
  } catch (e) { feedback.value=t(e instanceof TypeError ? 'ai.address' : vectorError(e)) }
  finally { busy.value=false; probe=undefined }
}
function confirmDelete() {
  dialog.warning({title:t('vec.delete'),content:t('vec.deleteHint'),positiveText:t('vec.delete'),
    negativeText:t('common.cancel'),onPositiveClick:()=>action('delete')})
}
function start() {
  const work=preview.value
  if (!work || dirty.value || disabled.value) return
  preview.value=undefined
  void build(work)
}
</script>

<template>
  <div class="vector-settings">
    <div class="line">
      <strong>{{ t('vec.hybrid') }}</strong>
      <n-switch v-model:value="draft.enabled" :disabled="disabled" :aria-label="t('vec.hybrid')" />
    </div>
    <small>{{ t('vec.hint') }}</small>
    <section class="summary">
      <div class="line"><strong>{{ t('vec.shared') }}</strong>
        <span v-if="info">{{ info.count }} {{ t('vec.records') }}</span>
      </div>
      <small v-if="info && !dirty">{{ t(info.bad ? 'vec.index' : info.compatible ? 'vec.ready' : info.count ? 'vec.mismatch' : 'vec.emptyIndex') }}
        {{ info.staged.length ? t('vec.pending',{n:info.staged.length}) : '' }}</small>
      <small v-if="dirty">{{ t('vec.unsaved') }}</small>
      <template v-if="job.running || job.message">
        <progress v-if="job.total" :value="job.done" :max="job.total" />
        <div class="line" role="status">
          <span>{{ t(job.running ? job.pause ? 'vec.pausing' : 'vec.building' : job.message) }} · {{ job.done }}/{{ job.total }} · {{ job.tokens }} tokens</span>
          <n-button v-if="job.running" size="small" :disabled="job.pause" @click="pause">{{ t('vec.pause') }}</n-button>
        </div>
      </template>
      <div class="buttons">
        <n-button type="primary" size="small" data-vec="update" :disabled="disabled || dirty" @click="action('update')">{{ t(info?.staged.length || info?.rebuilding ? 'vec.resume' : 'vec.update') }}</n-button>
        <n-button size="small" :disabled="disabled || dirty" @click="action('rebuild')">{{ t('vec.rebuild') }}</n-button>
        <n-button type="error" quaternary size="small" :disabled="disabled" @click="confirmDelete">{{ t('vec.delete') }}</n-button>
      </div>
      <div v-if="preview" class="preview">
        <b>{{ t(preview.force ? 'vec.full' : 'vec.increment') }}</b>
        <p>{{ t('vec.estimate',{n:preview.books, total:preview.docs.size, pending:preview.pending.length, stale:preview.stale}) }}</p>
        <p>≈ {{ preview.tokens.toLocaleString() }} tokens · {{ cost }} · {{ (preview.docs.size*draft.dim*4/1048576).toFixed(2) }} MiB</p>
        <small>{{ t('vec.estimateHint') }}</small>
        <p>{{ draft.base }}<br />{{ draft.model }} · {{ draft.dim }}D · {{ draft.fields.map(f=>t(f==='title'?'vec.bookTitle':'vec.'+f)).join('、') }}</p>
        <small>{{ t('vec.confirmHint') }}</small>
        <div class="buttons">
          <n-button type="primary" data-vec="start" size="small" :disabled="!preview.docs.size && !preview.state.compatible"
            @click="start">{{ t(preview.pending.length ? 'vec.start' : 'vec.apply') }}</n-button>
          <n-button size="small" @click="preview=undefined">{{ t('common.cancel') }}</n-button>
        </div>
      </div>
    </section>
    <fieldset :disabled="disabled">
      <div class="line"><strong>Embedding API</strong>
        <n-button size="tiny" :disabled="disabled" @click="useDefault">{{ t('vec.default') }}</n-button>
      </div>
      <label>Base URL<input v-model="draft.base" maxlength="512" spellcheck="false" /></label>
      <label>API Key<input v-model="secret" type="password" maxlength="2048" autocomplete="new-password"
        :placeholder="hasKey ? t('ai.keySaved') : t('ai.keyHint')" /></label>
      <div class="line"><small>{{ t('vec.keyHint') }}</small>
        <n-button v-if="hasKey" size="tiny" :disabled="disabled" @click="action('forget')">{{ t('ai.forget') }}</n-button>
      </div>
      <label>{{ t('ai.model') }}<input v-model="draft.model" maxlength="200" /></label>
      <div class="numbers">
        <label>{{ t('vec.dim') }}<input type="number" min="64" max="4096" v-model.number="draft.dim" /></label>
        <label>{{ t('vec.batch') }}<input type="number" min="1" max="10" v-model.number="draft.batch" /></label>
        <label>{{ t('vec.price') }}<input type="number" min="0" step="0.01" v-model.number="draft.price" /></label>
      </div>
      <label class="check"><input type="checkbox" v-model="draft.sendDim" />{{ t('vec.sendDim') }}</label>
      <strong>{{ t('vec.privacy') }}</strong>
      <small>{{ t('vec.fieldsHint') }}</small>
      <div class="buttons">
        <label v-for="f in fields" :key="f" class="check">
          <input type="checkbox" v-model="draft.fields" :value="f" />{{ t(f==='title'?'vec.bookTitle':'vec.'+f) }}
        </label>
      </div>
    </fieldset>
    <div class="actions">
      <span role="status">{{ notice }}</span><span role="alert">{{ feedback }}</span>
      <div class="buttons">
        <n-button size="small" :disabled="disabled || dirty" @click="action('test')">{{ t('ai.test') }}</n-button>
        <n-button type="primary" data-vec="save" :loading="busy" :disabled="disabled" @click="action('save')">{{ t('ai.save') }}</n-button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.vector-settings,fieldset,.summary { display:grid; gap:12px; min-width:0; }
fieldset { margin:0; border:0; padding:0; }
.summary { padding:14px; border:1px solid var(--shell-line); border-radius:12px; background:var(--shell-side); }
.line,.buttons,.check { display:flex; align-items:center; gap:8px; }
.buttons { flex-wrap:wrap; }
.line { justify-content:space-between; }
.numbers { display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); gap:10px; }
label { display:grid; gap:4px; min-width:0; }
input:not([type=checkbox]) { width:100%; box-sizing:border-box; color:inherit; font:inherit; border:1px solid var(--shell-edge);
  padding:7px 9px; background:var(--shell-side); border-radius:8px; }
input,progress { accent-color:var(--shell-accent); }
progress { width:100%; height:8px; }
small { color:var(--shell-dim); line-height:1.6; font-size:12px; }
.preview { border-top:1px solid var(--shell-line); padding-top:12px; overflow-wrap:anywhere; }
.preview p { margin:6px 0; }
.preview .buttons { margin-top:10px; }
.actions { position:sticky; bottom:-18px; background:var(--shell-canvas); display:flex; align-items:center; gap:8px; justify-content:space-between;
  padding:12px 0; border-top:1px solid var(--shell-line); }
.actions .buttons { flex-shrink:0; }
[role=status] { color:var(--shell-hot); }
[role=alert] { color:#db6055; }
</style>
