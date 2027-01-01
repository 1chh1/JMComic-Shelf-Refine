<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { ObjectDirective } from 'vue'
import { PhArrowClockwise, PhCaretRight, PhMagnifyingGlass } from '@phosphor-icons/vue'
import { useStore } from '../../store'
import { t } from '../../i18n'
import { normalizeAuthorName } from '../../authorNames'
import { useAuthorFollowing } from '../../shared/useAuthorFollowing'
import { useAuthorWorks } from '../../shared/useAuthorWorks'
import { pendingIds, works } from '../../shared/authorWorks'
import AuthorTransfer from '../../shared/AuthorTransfer.vue'
import MobileSheet from '../components/MobileSheet.vue'
import MobileFollow from '../components/MobileFollow.vue'
import FollowBooks from '../components/FollowBooks.vue'
import type { MobileScreen, ScreenTarget } from '../useNavStack'

const props = defineProps<{active:boolean; feed?:boolean; author?:string}>()
const emit = defineEmits<{navigate:[screen:MobileScreen,target:ScreenTarget];login:[]}>()
const store = useStore()
const follows = useAuthorFollowing()
const library = useAuthorWorks()
const root = ref<HTMLElement>()
const query = ref('')
const limit = ref(30)
const columns = ref(3)
const manage = ref(false)
const rows = computed(() => !props.feed && !props.author)
const filtered = computed(() => {
  const term = normalizeAuthorName(query.value).toLocaleLowerCase()
  return follows.authors.filter(a => !term || a.name.toLocaleLowerCase().includes(term))
})
const scope = computed(() => props.author ? [props.author] : rows.value ? filtered.value.map(a => a.name) : undefined)
const current = computed(() => props.author ? library.lists.get(props.author) : undefined)
const followed = computed(() => !props.author || follows.isFollowing(props.author))
const enabled = computed(() => props.active && store.userProfile && follows.ready && followed.value && follows.authors.length)
const running = computed(() => library.progress.running)
const busy = computed(() => running.value || follows.busy)
const canRefresh = computed(() => !!enabled.value && !busy.value && scope.value?.length !== 0)
function refresh() {
  if (canRefresh.value) return run(() => library.refresh(scope.value))
}
defineExpose({refresh,canRefresh})
const errors = computed(() => [...library.errors.keys()].filter(n => !scope.value || scope.value.includes(n)))
const books = computed(() => props.author ? library.byAuthor(props.author,0,limit.value+1) : library.feedPage(0,limit.value+1))
const coverage = computed(() => {
  if (!props.author) return library.coverage
  const c = current.value
  return { missing: Number(!c), more: Number(!!c?.next), incomplete:Number(!!c?.incomplete),
    unresolved: c ? pendingIds(c).length : 0 }
})
const partial = computed(() => Object.values(coverage.value).some(Boolean))
const canLoad = computed(() => books.value.length > limit.value || coverage.value.more || coverage.value.unresolved)

// Root screens and pushed layers stay mounted underneath the active view.
// Only the current view may start work, and only its owner can cancel it.
let generation = 0
let owned = false
let timer: ReturnType<typeof setTimeout> | undefined
async function run(action:()=>Promise<unknown>) {
  if (!enabled.value || running.value) return
  const ticket = generation
  owned = true
  try { await action() }
  finally { if (ticket === generation) owned = false }
}
function stop() {
  generation++
  clearTimeout(timer)
  queued.clear()
  if (owned) library.cancel()
  owned = false
}
const visible = new Set<string>()
const queued = new Set<string>()
function schedule() {
  clearTimeout(timer)
  timer = setTimeout(async () => {
    if (!enabled.value || !rows.value || busy.value) return
    const names = [...queued].filter(n => visible.has(n))
    queued.clear()
    if (!names.length) return
    const ticket = generation
    await run(() => library.visible(names))
    if (ticket !== generation) return
    const short = names.filter(n => {
      const c = library.lists.get(n)
      return visible.has(n) && c && !library.errors.has(n) && works(c).length < columns.value && pendingIds(c).length
    })
    if (short.length) await run(() => library.verify(short))
  }, 65)
}
const observer = new IntersectionObserver(entries => {
  for (const entry of entries) {
    const name = (entry.target as HTMLElement).dataset.author!
    if (entry.isIntersecting) {visible.add(name); queued.add(name)}
    else {visible.delete(name); queued.delete(name)}
  }
  schedule()
},{rootMargin:'100px 0px'})
const vObserve: ObjectDirective<HTMLElement> = {
  mounted: el => observer.observe(el),
  unmounted(el) { observer.unobserve(el); visible.delete(el.dataset.author!); queued.delete(el.dataset.author!) },
}
watch(busy,b => { if (!b && queued.size) schedule() })
async function activate() {
  stop()
  const ticket = generation
  await nextTick()
  if (!enabled.value || ticket !== generation) return
  if (rows.value) {
    visible.forEach(n => queued.add(n))
    schedule()
    return
  }
  if (props.feed) await run(() => library.hydrate())
  if (ticket === generation) await run(() => library.visible(scope.value ?? follows.authors.map(a => a.name)))
}
watch([() => props.active, () => follows.authors],activate,{immediate:true,flush:'sync'})
watch(() => store.userProfile?.uid, () => { query.value=''; limit.value=30; manage.value=false })
const resize = new ResizeObserver(([entry]) => {
  const width = entry.contentRect.width
  if (width > 0) columns.value = Math.max(2, Math.min(6, Math.floor((width+10)/98)))
})
onMounted(() => resize.observe(root.value!))
onBeforeUnmount(() => {stop();observer.disconnect();resize.disconnect()})
async function more() {
  if (busy.value) return
  const ticket = generation
  if (books.value.length <= limit.value) await run(() => library.loadMore(scope.value))
  if (ticket === generation && books.value.length > limit.value) limit.value += 30
}
function hint(name:string) {
  const c = library.lists.get(name)
  if (library.errors.has(name)) return library.errors.get(name)
  if (!c) return t(running.value ? 'following.loading' : 'following.waiting')
  return t(c.next || c.incomplete || pendingIds(c).length ? 'following.partial' : 'following.none')
}
</script>

<template>
  <section ref="root" class="mobile-following" :class="{'ref-page':author}" :style="{'--follow-cols':columns}">
    <div v-if="!store.userProfile" class="ref-empty">
      {{t('following.guest')}}<br><button class="ref-primary" @click="emit('login')">登录账号</button>
    </div>
    <div v-else-if="!follows.ready" class="ref-empty">
      {{follows.error || t('following.loading')}}
      <button v-if="follows.error" class="ref-primary" @click="follows.refresh()">{{t('following.retry')}}</button>
    </div>
    <template v-else>
      <div class="follow-tools">
        <template v-if="author"><h2>{{author}}</h2><MobileFollow :author="author"/></template>
        <template v-else-if="rows">
          <strong>{{t('following.count',{n:follows.authors.length})}}</strong>
          <button class="manage" @click="manage=true">导入 / 导出</button>
        </template>
        <strong v-else>{{t('following.newest')}}</strong>
        <button v-if="running" class="refresh" @click="stop">{{t('authorTransfer.cancel')}} {{library.progress.done}}/{{library.progress.total}}</button>
        <button v-else-if="enabled && !feed" class="refresh" :disabled="!canRefresh"
          @click="refresh"><PhArrowClockwise :size="16"/>{{t('following.refresh')}}</button>
      </div>
      <p v-if="!followed || !follows.authors.length" class="ref-empty">{{!followed?'已取消关注，重新关注后可查看作品。':t('following.empty')}}</p>
      <template v-else>
        <div v-if="errors.length || library.cacheErrors.size || library.progress.cancelled" class="notice" role="status">
          <span v-if="library.cacheErrors.size">{{t('following.cache')}}</span>
          <span v-if="library.progress.cancelled">{{t('following.stopped')}}</span>
          <template v-if="errors.length">
            {{t('following.fail',{n:errors.length})}}
            <button @click="run(()=>library.refresh(errors))" :disabled="busy">{{t('following.retry')}}</button>
          </template>
        </div>
        <template v-if="rows">
          <label class="follow-search"><PhMagnifyingGlass/><input type="search" v-model="query"
            :placeholder="t('following.search')" :aria-label="t('following.search')"/></label>
          <p v-if="!filtered.length" class="ref-empty">{{t('following.noAuthor')}}</p>
          <section v-for="a in filtered" :key="a.name" class="author-row" :data-author="a.name" v-observe>
            <div class="byline">
              <button class="author-name" @click="emit('navigate','authorWorks',{authorName:a.name})">{{a.name}}</button>
              <MobileFollow :author="a.name"/>
              <button class="all" @click="emit('navigate','authorWorks',{authorName:a.name})">{{t('following.all')}}<PhCaretRight/></button>
            </div>
            <FollowBooks v-if="library.byAuthor(a.name,0,1).length" :books="library.byAuthor(a.name,0,columns)"
              @navigate="(s,target)=>emit('navigate',s,target)"/>
            <div v-else class="placeholder">{{hint(a.name)}}</div>
          </section>
        </template>
        <template v-else>
          <div class="info">
            {{author?t('following.newest'):t('following.count',{n:follows.authors.length})}}
            <span v-if="partial"> · {{t('following.partial')}}</span>
            <span v-if="coverage.unresolved"> · {{t('following.pending',{n:coverage.unresolved})}}</span>
          </div>
          <FollowBooks v-if="books.length" :books="books.slice(0,limit)" :feed="feed" @navigate="(s,target)=>emit('navigate',s,target)"/>
          <p v-else class="ref-empty">{{t(running?'following.loading':'following.none')}}</p>
          <button v-if="canLoad" class="more" :disabled="busy" @click="more">{{t('following.more')}}</button>
          <button v-if="coverage.incomplete" class="more" :disabled="busy" @click="run(()=>library.refresh(scope))">{{t('following.recheck')}}</button>
        </template>
      </template>
    </template>
    <MobileSheet v-model:showing="manage" :title="t('authorTransfer.title')">
      <AuthorTransfer v-if="manage" open class="transfer-sheet"/>
    </MobileSheet>
  </section>
</template>

<style scoped>
.mobile-following { min-width:0; overflow-wrap:anywhere; color:var(--m-ink, #20232b) }
.follow-tools,.byline,.follow-search,.notice { display:flex; flex-wrap:wrap; align-items:center; gap:6px 9px }
.follow-tools { min-height:44px; font-size:14px; margin-bottom:8px }
.follow-tools h2 { font-size:18px; margin:0; min-width:0; flex:1 1 110px }
.follow-tools button.refresh,.byline button.all,.follow-tools button.manage,.notice button { display:inline-flex; align-items:center; gap:4px; color:var(--m-accent, #b24918); font-size:13px; min-height:42px; flex:none }
.follow-tools .refresh,.byline .all { margin-left:auto }
.follow-search { padding:0 12px; border-radius:12px; background:var(--m-panel, #f5f6f8); color:var(--m-muted, #737987); flex-wrap:nowrap }
.follow-search input { min-height:42px; flex:1; min-width:0; font-size:15px; color:var(--m-ink, #20232b); background:none; border:none }
.author-row { border-bottom:1px solid var(--m-line, #edf0f3); padding:13px 0 18px }
.byline { margin-bottom:9px }
.byline button.author-name { min-height:42px; font-weight:700; font-size:16px; min-width:0; flex:1 1 85px; text-align:left; overflow-wrap:anywhere }
.placeholder { display:grid; place-items:center; height:clamp(140px,45vw,225px); background:var(--m-panel, #f5f6f8); border-radius:10px; color:var(--m-muted, #737987); font-size:13px }
.info,.notice { color:var(--m-muted, #737987); font-size:12px; margin:0 0 14px }
.mobile-following button.more { display:block; width:100%; min-height:46px; background:var(--m-panel, #f5f6f8); color:var(--m-accent, #b24918); border-radius:12px; margin-top:16px }
.transfer-sheet { margin:0; border:0; padding:0 }
.transfer-sheet :deep(summary) { display:none }
</style>
