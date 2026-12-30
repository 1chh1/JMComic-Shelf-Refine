<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { NButton, NInput, NSelect, NSpin } from 'naive-ui'
import { PhSparkle, PhGearSix, PhBookOpen, PhArrowUpRight } from '@phosphor-icons/vue'
import { invoke } from '@tauri-apps/api/core'
import { settings, presets } from '../ai/config'
import { keywords, library, recommend, type Snapshot, type Hit } from '../ai/search'
import { errorName, transport } from '../ai/transport'
import { useI18n } from '../i18n'
import { useStore } from '../store'
import { openComicDetail } from '../openComicDetail'
import { PROTOCOL_BASE } from '../reader/protocol'
import { coverThumbUrl } from '../reader/protocol'
import { onlineSearch, type RemoteHit } from '../ai/online'
import { modes, remember, contextualize, combine, interests, type Mode, type Result, type Turn } from '../ai/discovery'
import { onlineCatalog, knownFavorites } from '../desktop/onlineCatalog'
import FavoriteButton from '../components/FavoriteButton.vue'
import { openComicMenu } from '../components/comicActions'
import BookmarkBadge from '../components/BookmarkBadge.vue'

import { preferences, embedding, semantic, job } from '../ai/vectors'
import SimilarBooks from '../ai/SimilarBooks.vue'

defineEmits<{ configure: []; vectors: [] }>()
const seed = ref<number>()
const hybrid = ref('')
const embedTokens = ref(0)
let retrieval: ReturnType<typeof embedding> | undefined
const store = useStore()
const { t,locale } = useI18n()
const query = ref('')
const uid = ref('')
const scope = ref('all')
const archive = shallowRef<Snapshot>()
const covers = shallowRef(new Set<number>())
const hits = shallowRef<Result[]>([])
const mode = ref<Mode>('local')
const online = computed(()=>mode.value==='web')
const local = computed(()=>mode.value==='local' || mode.value==='combined')
const personal = computed(()=>mode.value==='discover')
const excludeKnown = ref(true)
const searchTerms = ref<string[]>([])
const warning = ref('')
const sideError = ref('')
type Question = { text:string; mode:Mode }
const history = ref<Question[]>([])
const expanded = ref(true)
const turns = shallowRef<Turn[]>([])
const follow = ref(false)
const muted = ref<string[]>([])
const profile = computed(()=>personal.value ? interests(books.value,store.config?.blockedTags || []) : [])
function toggleTrait(key:string) {
  muted.value = muted.value.includes(key) ? muted.value.filter(x=>x!==key) : [...muted.value,key]
}
const selected = computed(()=>profile.value.filter(p=>!muted.value.includes(p.field+':'+p.name)).map(p=>t('online.'+p.field)+' · '+p.name))
function chooseMode(value:Mode) {
  if (mode.value === value || phase.value) return
  clear()
  mode.value = value
  query.value = ''
  expanded.value = true
}
function replay(item:Question) {
  if (phase.value || !settings.value.enabled) return
  chooseMode(item.mode)
  follow.value = false
  query.value = item.text
  void search()
}
const question = ref('')
const phase = ref('')
const error = ref('')
const tokens = ref(0)
const sent = ref(0)
const accounts = computed(() => [{value:'',label:t('ai.allAccounts')}, ...Object.entries(archive.value?.accounts || {})
  .map(([value,a]) => ({value,label:a.username + ' · ' + value}))])
const scopes = computed(() => ['all','unique','duplicates'].map(value => ({value,label:t('libraryUI.'+value)})))
const books = computed(() => archive.value ? library(archive.value,uid.value,scope.value) : [])
const model = computed(() => settings.value.profiles[settings.value.provider]!)
const provider = computed(() => presets[settings.value.provider]?.[0])
const shared = computed(() => (['alias','tags','notes'] as const).filter(k => settings.value[k]).map(k => t('ai.'+k)))
let run = 0
let pending: ReturnType<typeof transport> | undefined
function clear() {
  run++
  turns.value = []
  follow.value = false
  sideError.value = ''
  retrieval?.cancel()
  retrieval = undefined
  seed.value = undefined
  hybrid.value = ''
  embedTokens.value = 0
  pending?.cancel()
  pending = undefined
  question.value = error.value = phase.value = ''
  hits.value = []
  searchTerms.value = []
  warning.value = ''
  tokens.value = sent.value = 0
}
async function load() {
  clear()
  const id = run
  phase.value = 'loading'
  try {
    const snapshot = await invoke<Snapshot>('get_favorites_overview')
    if (id !== run) return
    if (uid.value && !snapshot.accounts[uid.value]) uid.value = ''
    archive.value = snapshot
    covers.value = new Set()
    const ids = await invoke<number[]>('overview_cover_index',{epoch:snapshot.epoch || ''}).catch(() => [])
    if (id === run) covers.value = new Set(ids)
  } catch {
    if (id === run) { archive.value = undefined; error.value = 'loadError' }
  } finally { if (id === run) phase.value = '' }
}
watch(() => [store.currentTabName,store.userProfile?.uid] as const, ([tab,account],previous) => {
  if (previous && account !== previous[1]) {
    history.value = []
    muted.value = []
    uid.value = query.value = ''
    archive.value = undefined
  }
  if (tab === 'ai') void load()
  else clear()
}, {immediate:true})
watch([scope,uid],()=>{ muted.value=[] },{flush:'sync'})
watch([scope,uid,settings,preferences,excludeKnown,muted],clear,{flush:'sync'})
onBeforeUnmount(clear)
const batch = shallowRef<number[]>([])
async function search(again=false) {
  const retryTurns = turns.value
  const lastBatch = again ? hits.value : []
  const skipIds = again ? [...batch.value,...hits.value.map(h=>h.book.id)].slice(-200) : []
  if (follow.value && !query.value.trim()) return
  const input = again ? question.value : query.value.trim() ? query.value : personal.value ? t('online.suggest') : ''
  if (!input || phase.value || (mode.value==='local' && !books.value.length) || !settings.value.enabled) return
  const previous = again ? turns.value.slice(0,-1) : follow.value ? turns.value : []
  const traits = personal.value ? selected.value : []
  if (personal.value && !again && !traits.length && !query.value.trim()) return
  const prompt = contextualize(input,previous,traits)
  const priorLocal = previous[previous.length-1]?.localIds || []
  let resultLimit = 20
  clear()
  const id = run
  const config = settings.value
  history.value = [{text:input,mode:mode.value},...history.value].slice(0,10)
  expanded.value = false
  question.value = input
  phase.value = 'loading'
  const check = () => { if (id !== run) throw Error('cancelled') }
  const api = transport(config)
  pending = api
  const ask = async (system:string,content:string) => {
    check()
    const reply = await api.ask(system,content)
    check()
    tokens.value += reply.tokens || 0
    return reply
  }
  async function fromWeb(skip:Set<number>) {
    const known = excludeKnown.value
      ? await knownFavorites(store.userProfile?.uid).catch(()=>{ throw Error('knownFailed') })
      : new Set<number>()
    check()
    phase.value = 'planning'
    const count = sent.value
    const outcome = await onlineSearch({
      query:prompt, ask, catalog:onlineCatalog, limit:config.limit, traditional:locale.value==='zh-TW',
      known, excludeKnown:excludeKnown.value, blocked:[...(store.config?.blockedTags || [])], check, skip,
      progress(stage,n,words) { check(); phase.value=stage; sent.value=count+(stage==='ranking'?n:0); searchTerms.value=words },
    })
    check()
    warning.value = outcome.fallback ? 'unranked' : outcome.partial ? 'partial' : ''
    resultLimit = Math.min(resultLimit,outcome.limit)
    return outcome.hits
  }
  async function fromLibrary() {
    const current = await invoke<Snapshot>('get_favorites_overview').catch(() => undefined)
    check()
    if (!current || (uid.value && !current.accounts[uid.value])) throw Error('loadError')
    if (archive.value?.epoch !== current.epoch) covers.value = new Set()
    archive.value = current
    if (priorLocal.length) {
      const visible = new Set(books.value.map(book=>book.id))
      if (priorLocal.some(id=>!visible.has(id))) throw Error('contextChanged')
    }
    if (!books.value.length) throw Error('noBooks')
    phase.value = 'planning'
    let scores: Map<number,number> | undefined
    if (preferences.value.enabled && !job.running) {
      retrieval = embedding(preferences.value)
      try {
        const found = await semantic(books.value,[...previous.map(x=>x.text),input].join('\n'),retrieval)
        check()
        scores = found.scores
        embedTokens.value = found.tokens
        hybrid.value = scores.size ? 'hybrid' : 'fallback'
      } catch {
        check()
        hybrid.value = 'fallback'
      } finally { if (id === run) retrieval = undefined }
    } else if (preferences.value.enabled) hybrid.value = 'fallback'
    check()
    const result = await recommend(books.value,prompt,config,ask, n => {
      check(); sent.value = n; phase.value = 'ranking'
    }, locale.value === 'zh-TW',scores)
    resultLimit = result.limit
    return result.hits
  }
  function code(e:unknown) {
    return e instanceof Error && ['catalogFailed','knownFailed','loadError','noBooks','contextChanged'].includes(e.message) ? e.message : errorName(e)
  }
  try {
    if (personal.value) {
      const current = await invoke<Snapshot>('get_favorites_overview').catch(()=>undefined)
      check()
      if (!current) throw Error('loadError')
      archive.value = current
      if (JSON.stringify(traits)!==JSON.stringify(selected.value)) {
        sideError.value = t('online.changed')
        return
      }
    }
    let own:Hit[] = []
    let remote:RemoteHit[] = []
    // Serial calls share one cancellable transport. No private candidate rows enter the web planner.
    if (local.value) {
      try { own = await fromLibrary() }
      catch (e) {
        check()
        if (mode.value==='local' || code(e)==='contextChanged' || (priorLocal.length && code(e)==='loadError')) throw e
        sideError.value = t('online.local')+' · '+t('ai.'+code(e))
      }
    }
    check()
    if (mode.value!=='local') {
      try { remote = await fromWeb(new Set([...skipIds,...own.map(x=>x.book.id)])) }
      catch (e) {
        check()
        if (!own.length) throw e
        sideError.value = t('online.web')+' · '+t('ai.'+code(e))
      }
    }
    check()
    batch.value = skipIds
    hits.value = combine(own,remote).slice(0,resultLimit)
    if (previous.length) { follow.value = true; query.value = '' }
    turns.value = [...previous,remember(input,hits.value)].slice(-3)
  } catch (e) {
    if (id === run) {
      error.value = code(e)
      if (error.value==='contextChanged') return
      if (!previous.length && mode.value==='local' && !['empty','noBooks','loadError'].includes(error.value)) hits.value = keywords(books.value,input)
      if (again) {
        hits.value = lastBatch
        turns.value = retryTurns
        sideError.value = t('online.retained')
      } else {
        turns.value = previous
        follow.value = previous.length > 0
      }
    }
  } finally {
    if (id === run) { phase.value = ''; pending = undefined }
  }
}
</script>

<template>
  <section class="ai-page">
    <div class="ai-bar">
      <div class="modes">
        <button v-for="item in modes" :key="item" :disabled="!!phase" :aria-pressed="mode === item"
          @click="chooseMode(item)">{{ t('online.'+item) }}</button>
      </div>
      <span v-if="!online" class="scope"><PhBookOpen :size="18" />{{ t('ai.range',{n:books.length}) }}</span>
      <n-button v-if="!online" size="small" quaternary :disabled="!!phase" @click="load">{{ t('common.refresh') }}</n-button>
      <n-button v-if="local" class="ml-auto" size="small" :disabled="!!phase" @click="$emit('vectors')">{{ t('vec.title') }}{{ job.running ? ' · '+job.done+'/'+job.total : '' }}</n-button>
      <n-button size="small" :class="{ 'ml-auto':online }" :disabled="!!phase" @click="$emit('configure')">
        <template #icon><PhGearSix /></template>{{ t('ai.service') }}
      </n-button>
    </div>
    <div class="composer">
      <div class="ai-bar">
        <PhSparkle class="spark" weight="fill" :size="23" /><strong>{{ t(follow?'online.next':personal?'online.discover':mode==='combined'?'online.both':online?'online.heading':'ai.heading') }}</strong>
        <span class="model ml-auto truncate" :title="model.model">{{ settings.enabled ? provider + ' · ' + model.model : t('ai.off') }}</span>
      </div>
      <div v-if="personal" class="traits">
        <small>{{ t('online.taste') }}</small>
        <div class="ai-bar">
          <label v-for="p in profile" :key="p.field+p.name" class="exclude">
            <input type="checkbox" :disabled="!!phase" :checked="!muted.includes(p.field+':'+p.name)" @change="toggleTrait(p.field+':'+p.name)" />
            {{ t('online.'+p.field) }} · {{ p.name }} ({{ p.count }})
          </label>
          <small v-if="!profile.length">{{ t('online.noProfile') }}</small>
        </div>
      </div>
      <div v-if="turns.length" class="thread">
        <div v-for="(turn,i) in turns" :key="i" class="truncate" :title="turn.text">{{ i+1 }} · {{ turn.text }}</div>
        <div class="ai-bar">
          <n-button size="small" :type="follow?'primary':'default'" @click="follow=!follow; query=''">{{ t(follow?'online.independent':'online.follow') }}</n-button>
          <n-button v-if="personal && hits.length && !follow" size="small" @click="search(true)">{{ t('online.again') }}</n-button>
          <small>{{ t(follow?'online.context':'online.fresh') }}</small>
        </div>
      </div>
      <n-input v-model:value="query" type="textarea" :disabled="!!phase" :maxlength="700" :rows="3" :resizable="false"
        :placeholder="t(follow?'online.more':personal?'online.suggest':online?'online.placeholder':'ai.placeholder')" @keydown.ctrl.enter.prevent="search()" />
      <div class="ai-bar">
        <label v-if="mode!=='local'" class="exclude"><input type="checkbox" v-model="excludeKnown" :disabled="!!phase" /> {{ t('online.exclude') }}</label>
        <n-select v-if="!online" v-model:value="uid" class="picker" :disabled="!!phase" :options="accounts" size="small" />
        <n-select v-if="!online" v-model:value="scope" class="picker" :disabled="!!phase" :options="scopes" size="small" />
        <n-button v-if="phase && phase !== 'loading'" class="ml-auto" @click="clear">{{ t('common.cancel') }}</n-button>
        <n-button v-else-if="!settings.enabled" type="primary" class="ml-auto" @click="$emit('configure')">{{ t('ai.setup') }}</n-button>
        <n-button v-else class="ml-auto" type="primary" data-ai="search" :disabled="(!query.trim() && !(personal && !follow && selected.length)) || !!phase || (mode==='local' && !books.length)" @click="search()">
          <template #icon><PhSparkle /></template>{{ t(follow?'online.follow':personal?'online.discover':'ai.title') }}
        </n-button>
      </div>
      <small v-if="mode==='combined'" class="block">{{ t('online.dual') }}</small>
      <small v-if="mode!=='local'" class="block">{{ t('online.privacy',{n:settings.limit}) }}</small>
      <small v-if="local && settings.enabled && preferences.enabled" class="block mb-1">{{ t('vec.extra',{model:preferences.model}) }}</small>
      <small v-if="local">{{ t('ai.disclose',{n:settings.limit}) }}{{ shared.length ? ' · ' + shared.join('、') : '' }}</small>
    </div>
    <div v-if="phase" role="status" class="status"><n-spin :size="18" />{{ t('ai.'+phase,{n:sent}) }}</div>
    <template v-else>
      <div v-if="error" role="alert">{{ t('ai.'+error) }} {{ mode==='local' && hits.length ? t('ai.fallback') : '' }}</div>
      <div v-else-if="mode==='local' && !books.length" class="status">{{ t('ai.noBooks') }}</div>
      <section class="recent">
        <div class="ai-bar">
          <button class="history-toggle" :aria-expanded="expanded" @click="expanded=!expanded">
            {{ t('online.recent') }} · {{ history.length }} {{ expanded ? '−' : '+' }}
          </button>
          <small>{{ t('online.memory') }}</small>
          <n-button v-if="history.length" size="tiny" quaternary class="ml-auto" @click="history=[]">{{ t('online.erase') }}</n-button>
        </div>
        <div v-if="expanded" class="examples">
          <button v-for="(item,i) in history" :key="i" :disabled="!settings.enabled || (item.mode==='local' && !books.length)"
            :title="item.text" @click="replay(item)">
            <small>{{ t('online.'+item.mode) }}</small><span class="truncate">{{ item.text }}</span><PhArrowUpRight />
          </button>
        </div>
      </section>
      <small v-if="sideError" role="alert" class="block">{{ sideError }}</small>
      <small v-if="warning" role="alert">{{ t('online.'+warning) }}</small>
      <div v-if="searchTerms.length" class="terms">{{ t('online.terms') }} · {{ searchTerms.join(' / ') }}</div>
      <div v-if="question" class="ai-bar">
        <strong class="truncate" :title="question">{{ question }}</strong>
        <small>{{ t('ai.summary',{n:hits.length,sent}) }}{{ tokens ? ' · ' + tokens + ' tokens' : '' }}</small>
        <n-button size="tiny" quaternary @click="clear(); query = ''; expanded = true">{{ t('ai.clear') }}</n-button>
      </div>
      <small v-if="hybrid" class="block mb-2">{{ t('vec.'+hybrid) }}{{ embedTokens ? ' · Embedding '+embedTokens+' tokens' : '' }}</small>
      <div class="results">
        <article v-for="{book,reason,matched,similarity,remote} in hits" :key="book.id" class="result-wrap"
          @contextmenu="remote && openComicMenu($event,{id:book.id,title:book.title,author:book.author,favorite:remote.favorite})">
        <button class="ai-result" @click="openComicDetail(book.id)">
          <span class="jacket">
            <PhBookOpen :size="26" />
            <img v-if="remote" loading="lazy" alt="" :src="coverThumbUrl(book.id)" @error="($event.target as HTMLImageElement).hidden=true" />
            <img v-else-if="covers.has(book.id)" loading="lazy" alt="" :src="PROTOCOL_BASE+'/overview-cover/'+(archive?.epoch || 'initial')+'/'+book.id+'.jpg'"
              @error="($event.target as HTMLImageElement).hidden = true" />
            <BookmarkBadge :id="book.id" :favorite="remote?.favorite" />
          </span>
          <span class="description">
            <small v-if="mode==='combined'" class="tags">{{ t(remote?'online.web':'online.local') }}</small>
            <strong class="line-clamp-2">{{ book.alias || book.title }}</strong>
            <small v-if="book.alias" class="truncate">{{ book.title }}</small>
            <small class="truncate">JM{{ book.id }} · {{ book.author }} · {{ remote ? remote.category : book.owners.join(' / ') }}</small>
            <span v-if="remote && book.tags.length" class="tags truncate">{{ book.tags.join(' · ') }}</span>
            <span v-if="book.custom.length" class="tags truncate">{{ book.custom.join(' · ') }}</span>
            <span v-if="reason" class="reason">{{ reason }}</span>
            <small v-if="matched.length" class="truncate">{{ t(remote?'online.matched':'ai.matched') }}{{ matched.slice(0,5).join('、') }}</small>
          </span>
        </button>
        <div class="result-foot">
          <small v-if="similarity != null">{{ t('vec.cosine') }} {{ similarity.toFixed(3) }}</small>
          <template v-if="remote">
            <small>{{ t('online.actions') }}</small>
            <FavoriteButton :comic-id="book.id" :comic-title="book.title" :comic-author="book.author" :is-favorite="remote.favorite" variant="button" />
          </template>
          <n-button v-else size="tiny" quaternary type="primary" @click="seed=book.id">{{ t('vec.similar') }}</n-button>
        </div>
        </article>
      </div>
      <SimilarBooks v-if="seed" :id="seed" :uid="uid" :scope="scope" @close="seed=undefined" />
    </template>
  </section>
</template>

<style scoped>
.thread,.traits { margin-bottom:12px; padding:10px 12px; border-radius:9px; background:var(--shell-tint); font-size:13px; }
.thread .ai-bar,.traits .ai-bar { margin:8px 0 0; }
.traits label { max-width:100%; overflow-wrap:anywhere; }
.modes { display:flex; flex-wrap:wrap; gap:3px; padding:3px; background:var(--shell-side); border-radius:9px; }
.modes button { padding:6px 12px; border-radius:7px; }
.modes button[aria-pressed=true] { color:var(--shell-hot); background:var(--shell-tint); font-weight:600; }
.exclude { display:flex; align-items:center; gap:5px; cursor:pointer; }
.exclude input { accent-color:var(--shell-accent); }
.history-toggle { font-weight:600; }
.recent { margin:0 0 18px; }
.examples button span { flex:1; min-width:0; white-space:pre; }
.examples button { min-width:0; }
.examples { grid-template-columns:minmax(0,1fr); }
.terms { font-size:13px; color:var(--shell-dim); margin-bottom:10px; overflow-wrap:anywhere; }
button:disabled { cursor:default; opacity:.6; }
.ai-page { max-width:1080px; margin:auto; padding:16px clamp(14px,3vw,36px) 50px; color:var(--shell-ink); }
.ai-bar,.scope,.status,.examples button { display:flex; align-items:center; gap:9px; }
.ai-bar { flex-wrap:wrap; margin-bottom:12px; }
.scope,.model,small { color:var(--shell-dim); font-size:13px; }
.model { max-width:55%; }
.composer { border:1px solid var(--shell-edge); background:var(--shell-side); padding:18px; border-radius:15px; margin-bottom:22px; }
.composer strong { font-size:17px; }
.composer :deep(.n-input) { margin-bottom:12px; border-radius:10px; }
.composer .picker { width:clamp(120px,24%,205px); }
.composer small { font-size:12px; }
.spark,.tags { color:var(--shell-hot); }
.examples { display:grid; gap:8px; }
button { cursor:pointer; color:inherit; font:inherit; background:transparent; border:0; text-align:left; }
.examples button { padding:12px; justify-content:space-between; border-bottom:1px solid var(--shell-line); }
.examples button:hover,.ai-result:hover strong { color:var(--shell-hot); }
.status,[role=alert] { padding:20px 0; color:var(--shell-dim); }
[role=alert] { color:var(--shell-hot); }
.results { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,370px),1fr)); gap:12px; }
.result-wrap { min-width:0; border:1px solid var(--shell-line); border-radius:12px; overflow:hidden; }
.result-foot { display:flex; align-items:center; gap:12px; justify-content:flex-end; padding:0 12px 9px; }
.ai-result { width:100%; min-width:0; display:flex; gap:14px; align-items:flex-start; padding:14px; }
.ai-result:hover { background:var(--shell-side); border-color:var(--shell-accent); }
.jacket { width:88px; aspect-ratio:3/4; display:grid; place-items:center; background:var(--shell-tint); color:var(--shell-hot); position:relative; border-radius:8px; overflow:hidden; flex:none; }
.jacket img { position:absolute; width:100%; height:100%; object-fit:cover; }
.description { display:flex; flex-direction:column; gap:5px; min-width:0; overflow-wrap:anywhere; }
.description strong { font-size:15px; }
.tags { font-size:12px; }
.reason { font-size:13px; line-height:1.65; }
</style>
