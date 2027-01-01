<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { ObjectDirective } from 'vue'
import { PhArrowLeft, PhArrowClockwise, PhCaretRight, PhMagnifyingGlass, PhUsers, PhStack } from '@phosphor-icons/vue'
import { useStore } from '../../store'
import { t } from '../../i18n'
import { normalizeAuthorName } from '../../authorNames'
import { useAuthorFollowing } from '../../shared/useAuthorFollowing'
import { useAuthorWorks } from '../../shared/useAuthorWorks'
import { pendingIds, works } from '../../shared/authorWorks'
import AuthorTransfer from '../../shared/AuthorTransfer.vue'
import WorkGrid from './WorkGrid.vue'
import FollowButton from './FollowButton.vue'

const props = defineProps<{ active: boolean; feed?: boolean }>()
const store = useStore()
const follows = useAuthorFollowing()
const library = useAuthorWorks()
const panel = ref<HTMLElement>()
const selected = ref('')
const search = ref('')
const columns = ref(8)
const limit = ref(40)
const previous = { top: 0, limit: 40 }
const rows = computed(() => !props.feed && !selected.value)
const running = computed(() => library.progress.running)
const filtered = computed(() => {
  const q = normalizeAuthorName(search.value).toLocaleLowerCase()
  return follows.authors.filter(a => !q || a.name.toLocaleLowerCase().includes(q))
})
const scope = computed(() => selected.value ? [selected.value] : rows.value ? filtered.value.map(a => a.name) : undefined)
const grid = computed(() => selected.value ? library.byAuthor(selected.value, 0, limit.value + 1)
  : library.feedPage(0, limit.value + 1))
const current = computed(() => library.lists.get(selected.value))
const availability = computed(() => {
  const c = current.value
  if (!selected.value) return library.coverage
  return { missing: Number(!c), more: Number(!!c?.next), unresolved: c ? pendingIds(c).length : 0,
    incomplete: Number(c?.incomplete ?? false) }
})
const hasNext = computed(() => grid.value.length > limit.value || availability.value.more || availability.value.unresolved)
const errors = computed(() => [...library.errors.keys()].filter(name => !selected.value || name === selected.value))
const busy = computed(() => running.value || follows.busy)
const enabled = computed(() => props.active && follows.ready && !!store.userProfile && follows.authors.length > 0)
async function refresh() {
  if (busy.value || !props.active || !store.userProfile) return
  if (!follows.ready || !follows.authors.length) return follows.refresh()
  await library.refresh(scope.value)
}
defineExpose({ refresh })

let resize: ResizeObserver
const visible = new Set<string>()
const queued = new Set<string>()
let epoch = 0
let timer: ReturnType<typeof setTimeout> | undefined
function schedule() {
  clearTimeout(timer)
  timer = setTimeout(async () => {
    if (!enabled.value || !rows.value || running.value) return
    const names = [...queued].filter(name => visible.has(name))
    queued.clear()
    if (!names.length) return
    const ticket = epoch
    await library.visible(names)
    // One extra bounded batch if ambiguous credits left gaps in a visible row.
    if (ticket !== epoch || running.value || !rows.value) return
    const short = names.filter(name => {
      const c = library.lists.get(name)
      return c && visible.has(name) && !library.errors.has(name) &&
        works(c).length < columns.value && pendingIds(c).length
    })
    if (short.length) await library.verify(short)
  }, 60)
}
const observer = new IntersectionObserver(entries => {
  for (const entry of entries) {
    const name = (entry.target as HTMLElement).dataset.author!
    if (entry.isIntersecting) { visible.add(name); queued.add(name) }
    else { visible.delete(name); queued.delete(name) }
  }
  schedule()
}, { rootMargin: '160px 0px' })
const vObserve: ObjectDirective<HTMLElement> = {
  mounted: el => observer.observe(el),
  unmounted(el) { observer.unobserve(el); visible.delete(el.dataset.author!); queued.delete(el.dataset.author!) },
}
watch(running, value => { if (!value && queued.size) schedule() })
function stop() {
  epoch++
  queued.clear()
  clearTimeout(timer)
  library.cancel()
}
async function activate() {
  const ticket = ++epoch
  await nextTick()
  if (!enabled.value || epoch !== ticket) return
  if (rows.value) {
    visible.forEach(name => queued.add(name))
    schedule()
  } else {
    if (running.value) return
    if (!selected.value) await library.hydrate()
    if (ticket !== epoch || !enabled.value || running.value) return
    await library.visible(scope.value ?? follows.authors.map(a => a.name))
  }
}
watch(() => props.active, active => {
  if (!active) stop()
  else void activate()
}, { immediate: true, flush: 'sync' })
watch(() => store.userProfile?.uid, () => {
  selected.value = search.value = ''
  limit.value = 40
  if (panel.value) panel.value.scrollTop = 0
})
watch(() => follows.authors, () => {
  if (selected.value && !follows.isFollowing(selected.value)) back()
  else if (props.active) void activate()
})
watch(search, () => { if (panel.value) panel.value.scrollTop = 0 })
onMounted(() => {
  resize = new ResizeObserver(([entry]) => {
    const width = entry.contentRect.width
    if (width > 0) columns.value = Math.max(1, Math.min(8, Math.floor((width + 14) / 126)))
  })
  resize.observe(panel.value!)
})
onBeforeUnmount(() => {
  if (props.active) stop()
  observer.disconnect()
  resize.disconnect()
  clearTimeout(timer)
})
function showAuthor(name: string) {
  if (!follows.isFollowing(name)) return
  stop()
  previous.top = panel.value?.scrollTop ?? 0
  previous.limit = limit.value
  selected.value = name
  limit.value = 40
  if (panel.value) panel.value.scrollTop = 0
  void activate()
}
function back() {
  if (props.active) stop()
  selected.value = ''
  limit.value = previous.limit
  nextTick(() => { if (panel.value) panel.value.scrollTop = previous.top })
  if (props.active) void activate()
}
async function more() {
  if (busy.value) return
  const ticket = epoch
  if (grid.value.length <= limit.value) await library.loadMore(scope.value)
  if (ticket === epoch && grid.value.length > limit.value) limit.value += 40
}
function rowHint(name: string) {
  if (library.errors.has(name)) return library.errors.get(name)
  const c = library.lists.get(name)
  if (!c) return running.value ? t('following.loading') : t('following.waiting')
  if (pendingIds(c).length || c.next || c.incomplete) return t('following.partial')
  return works(c).length ? '' : t('following.none')
}
</script>

<template>
  <div ref="panel" class="following-panel" :style="{ '--columns': columns }">
    <div v-if="!store.userProfile || !follows.ready || !follows.authors.length" class="empty">
      <component :is="feed ? PhStack : PhUsers" :size="44" />
      <strong>{{ !store.userProfile ? t('following.guest') : !follows.ready ? follows.error || t('following.loading') : t('following.empty') }}</strong>
      <button v-if="follows.error" class="action" @click="follows.refresh()">{{ t('following.retry') }}</button>
      <AuthorTransfer v-if="store.userProfile && !feed" />
    </div>
    <template v-else>
      <div class="tools">
        <template v-if="selected">
          <button class="action" @click="back"><PhArrowLeft/>{{ t('following.back') }}</button>
          <h2>{{ selected }}</h2>
          <FollowButton :author="selected"/>
        </template>
        <template v-else-if="rows">
          <strong>{{ t('following.count', { n: follows.authors.length }) }}</strong>
          <label class="search"><PhMagnifyingGlass/><input v-model="search" type="search" :placeholder="t('following.search')" :aria-label="t('following.search')"/></label>
        </template>
        <strong v-else>{{ t('following.newest') }}</strong>
        <span class="spacer"/>
        <button v-if="running" class="action" @click="stop">{{ t('authorTransfer.cancel') }} · {{ library.progress.done }}/{{ library.progress.total }}</button>
        <span v-else class="updated" role="status">
          {{ rows ? t('following.recent') : t('following.shown', { n: Math.min(grid.length, limit) }) }}
        </span>
      </div>
      <AuthorTransfer v-if="rows"/>
      <div v-if="errors.length || library.cacheErrors.size || follows.error || library.progress.cancelled" class="notice" role="status">
        <span v-if="follows.error">{{ follows.error }}</span>
        <span v-if="library.progress.cancelled">{{ t('following.stopped') }}</span>
        <span v-if="library.cacheErrors.size">{{ t('following.cache') }}</span>
        <template v-if="errors.length">
          <span>{{ t('following.fail', { n: errors.length }) }}</span>
          <button class="link" :disabled="busy" @click="selected ? library.refresh([selected]) : library.retry()">{{ t('following.retry') }}</button>
        </template>
      </div>
      <template v-if="rows">
        <p v-if="!filtered.length" class="blank">{{ t('following.noAuthor') }}</p>
        <section v-for="a in filtered" :key="a.name" v-observe class="author-row" :data-author="a.name">
          <div class="byline">
            <button class="name" @click="showAuthor(a.name)">{{ a.name }}</button>
            <FollowButton :author="a.name"/>
            <span class="spacer"/>
            <button class="icon" :title="t('following.refresh')" :aria-label="t('following.refresh')" :disabled="busy" @click="library.refresh([a.name])"><PhArrowClockwise/></button>
            <button class="link" @click="showAuthor(a.name)">{{ t('following.all') }}<PhCaretRight/></button>
          </div>
          <WorkGrid v-if="library.byAuthor(a.name,0,1).length" :books="library.byAuthor(a.name,0,columns)"/>
          <div v-else class="blank placeholder">{{ rowHint(a.name) }}</div>
        </section>
      </template>
      <template v-else>
        <p class="summary" role="status">
          {{ selected ? t('following.newest') : t('following.count', { n: follows.authors.length }) }}
          <span v-if="availability.missing || availability.more || availability.incomplete || availability.unresolved"> · {{ t('following.partial') }}</span>
          <span v-if="availability.unresolved"> · {{ t('following.pending', { n: availability.unresolved }) }}</span>
        </p>
        <WorkGrid v-if="grid.length" :books="grid.slice(0, limit)" :feed="!selected" @author="showAuthor"/>
        <p v-else class="blank">{{ running ? t('following.loading') : t('following.none') }}</p>
        <div class="bottom">
          <button v-if="hasNext" class="action" :disabled="busy" @click="more">{{ t('following.more') }}</button>
          <button v-if="availability.incomplete" class="link" :disabled="busy" @click="library.refresh(scope)">{{ t('following.recheck') }}</button>
        </div>
      </template>
    </template>
  </div>
</template>

<style scoped>
.following-panel { height:100%; box-sizing:border-box; overflow:auto; padding:0 var(--shell-pad) 28px; color:var(--shell-ink); scrollbar-gutter:stable; }
.tools,.byline,.notice,.search,.action,.link,.icon,.bottom { display:flex; align-items:center; gap:8px; }
.tools,.byline,.notice { flex-wrap:wrap; }
.tools { position:sticky; top:0; z-index:2; background:var(--shell-canvas); border-bottom:1px solid var(--shell-line); padding:12px 0; gap:12px; }
.tools strong { font-size:15px; }
.spacer { flex:1 }
.search { min-width:0; background:var(--shell-side); border-radius:9px; padding:7px 10px; color:var(--shell-dim); }
.search:focus-within { outline:1px solid var(--shell-accent) }
input { border:0; outline:none; background:transparent; color:var(--shell-ink); width:160px; max-width:100%; min-width:0; }
button { font:inherit; color:inherit; background:none; border:none; cursor:pointer; padding:0; }
.action,.icon { font-size:14px; padding:7px 11px; border:1px solid var(--shell-edge); border-radius:8px; }
.icon { color:var(--shell-dim); border:0; padding:7px; font-size:16px; }
.link { color:var(--shell-hot); font-size:13px; gap:3px; }
button:enabled:hover { color:var(--shell-hot); }
.action:enabled:hover,.icon:enabled:hover { background:var(--shell-tint); }
.link:enabled:hover,.name:enabled:hover { text-decoration:underline; }
button:disabled { cursor:default; opacity:.55; }
.author-row { padding:17px 0 20px; border-bottom:1px solid var(--shell-line); }
.byline { margin-bottom:12px; }
.name,h2 { font-size:18px; line-height:1.4; font-weight:650; text-align:left; overflow-wrap:anywhere; margin:0; }
.notice,.summary,.blank,.empty,.updated { color:var(--shell-dim); }
.updated { font-size:13px; }
.notice { background:var(--shell-side); padding:9px 12px; margin:10px 0; border-radius:8px; }
.summary { font-size:13px; margin:12px 0 18px; }
.blank { text-align:center; padding:24px 0; }
.placeholder { display:grid; place-items:center; background:var(--shell-side); border-radius:8px; padding:0; height:clamp(130px,18vw,260px); }
.empty { min-height:70%; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:13px; }
.empty strong { text-align:center; }
.empty :deep(details) { max-width:min(100%,560px); }
.bottom { justify-content:center; padding:24px 0; }
</style>
