<script setup lang="ts">
import { onMounted, ref, shallowRef, watch } from 'vue'
import { useStore } from '../store'
import { NModal, NSpin, NEmpty } from 'naive-ui'
import { PhBookOpen } from '@phosphor-icons/vue'
import { invoke } from '@tauri-apps/api/core'
import { library } from './search'
import { similar, snapshot, vectorError } from './vectors'
import { PROTOCOL_BASE } from '../reader/protocol'
import { useI18n } from '../i18n'
import { openComicDetail } from '../openComicDetail'

const props = defineProps<{id:number; uid:string; scope?:string}>()
const emit = defineEmits<{close:[]}>()
const {t} = useI18n()
const store = useStore()
const list = ref<HTMLElement>()
let top = 0
watch([() => store.currentTabName, () => store.userProfile?.uid], () => emit('close'))
function restore() { if (list.value) list.value.scrollTop = top }
const loading = ref(true)
const error = ref('')
const title = ref('')
const matches = shallowRef<Awaited<ReturnType<typeof similar>>>([])
const covers = shallowRef(new Set<number>())
const epoch = ref('')
onMounted(async () => {
  try {
    const data = await snapshot()
    const books = library(data,props.uid,props.scope || 'all')
    const source = books.find(b=>b.id===props.id)
    if (!source) throw Error('missing')
    title.value = source.alias || source.title
    epoch.value = data.epoch || ''
    matches.value = await similar(books,props.id)
    covers.value = new Set(await invoke<number[]>('overview_cover_index',{epoch:epoch.value}).catch(()=>[]))
  } catch(e) { error.value = vectorError(e) }
  finally { loading.value = false }
})
function open(id:number) {
  top = list.value?.scrollTop ?? 0
  void openComicDetail(id)
}
</script>
<template>
  <n-modal v-if="!store.detailOpen" show preset="card" :mask-closable="false" :close-on-esc="false" @after-enter="restore" :title="t('vec.similar')" style="width:min(660px,94vw)" @update:show="v=>{if(!v) emit('close')}">
    <strong>{{ title || 'JM'+id }}</strong>
    <p class="explain">{{ t('vec.local') }}</p>
    <n-spin v-if="loading" :size="20" />
    <div v-else-if="error" role="alert">{{ t(error) }} {{ t('vec.open') }}</div>
    <n-empty v-else-if="!matches.length" :description="t('vec.none')" />
    <div v-else ref="list" class="similar-list">
      <button v-for="{book,score} in matches" :key="book.id" @click="open(book.id)">
        <img v-if="covers.has(book.id)" :src="PROTOCOL_BASE+'/overview-cover/'+(epoch || 'initial')+'/'+book.id+'.jpg'" loading="lazy" alt="" />
        <PhBookOpen v-else :size="26" />
        <span class="flex-1 min-w-0"><strong class="line-clamp-2">{{ book.alias || book.title }}</strong>
          <small class="block truncate">JM{{ book.id }} · {{ book.author }} · {{ book.custom.join(' · ') }}</small>
        </span>
        <span class="score" :title="t('vec.cosine')">{{ score.toFixed(3) }}</span>
      </button>
    </div>
  </n-modal>
</template>
<style scoped>
.similar-list { max-height:60vh; overflow:auto; }
.explain,small { color:var(--shell-dim); }
button { display:flex; width:100%; align-items:center; text-align:left; padding:10px; gap:12px; color:var(--shell-ink);
  background:none; border:none; border-bottom:1px solid var(--shell-line); cursor:pointer; }
button:hover { background:var(--shell-side); }
img { width:43px; height:57px; object-fit:cover; border-radius:6px; }
.score { color:var(--shell-hot); font-variant-numeric:tabular-nums; }
</style>
