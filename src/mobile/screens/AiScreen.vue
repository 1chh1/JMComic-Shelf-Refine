<script setup lang="ts">
import { useTabSwipe } from '../usePagerSwipe'
import {computed,nextTick,onBeforeUnmount,onMounted,ref,shallowRef,watch} from 'vue'
import {PhSparkle,PhArrowUp,PhArrowCounterClockwise} from '@phosphor-icons/vue'
import {useStore} from '../../store'
import {coverThumbUrl,PROTOCOL_BASE} from '../../reader/protocol'
import {interests,remember,type Result,type Turn} from '../../ai/discovery'
import {settings} from '../../ai/config'
import {preferences} from '../../ai/vectors'
import {t} from '../../i18n'
import {mobileSearch} from '../aiSearch'
import {books,keysReset,message} from '../models'
import {epoch,switching} from '../accounts'
import {archive,refreshLibrary,revision,rebuilt} from '../library'
import type {DetailTarget} from '../useNavStack'
import ModelSettings from '../components/ModelSettings.vue'

const emit=defineEmits<{navigate:[screen:'detail',target:DetailTarget]}>()
const modes=['本地','在线','综合','个性推荐']
const guides=['从收藏总览找作品，支持别名、备注和标签','输入关键词，到站内寻找作品','合并总览和站内结果，同一编号只显示一次','输入作者、标签或主题，寻找未收藏作品']
type Card={id:number;title:string;author:string;source:string;why:string}
type Entry={question:string;answer:string;cards:Card[];similar?:Card;failed?:boolean;kind?:'batch'|'follow';criteria?:string}
const turns=ref<Entry[]>([]),mode=ref(0),input=ref(''),running=ref(false),exclude=ref(true)
useTabSwipe('ai',mode,modes.length,i=>{mode.value=i},()=>running.value)
const cloud=ref(mode.value!==0),semantic=ref(false),feed=ref<HTMLElement>()
const uid=ref(''),scope=ref('all')
const local=computed(()=>books(uid.value,scope.value))
const hasLocal=computed(()=>mode.value===0||mode.value===2)
// Keep the transcript separate from the last successful, explicitly linked search.
const thread=shallowRef<Turn[]>([])
const follow=ref(false)
let skipped:number[]=[],batchIds:number[]=[]
function independent(){
  thread.value=[]
  follow.value=false
  skipped=[]
  batchIds=[]
}
const store=useStore()
const networkCovers=ref(hasLocal.value)
const recent=ref<string[]>([])
const historyKey=computed(()=>'mobile.ai.questions.v1.'+(store.userProfile?.uid||'guest'))
watch(historyKey,key=>{
  recent.value=[]
  try{
    const rows:unknown=JSON.parse(localStorage.getItem(key)||'[]')
    if(Array.isArray(rows))recent.value=rows.filter(q=>typeof q==='string'&&q.trim()&&q.length<=700).slice(0,10)
  }catch{ /* unreadable history does not block search */ }
},{immediate:true,flush:'sync'})
function saveRecent(rows:string[]){
  recent.value=rows
  try{
    if(rows.length)localStorage.setItem(historyKey.value,JSON.stringify(rows))
    else localStorage.removeItem(historyKey.value)
  }catch{ /* storage unavailable: session only */ }
}
function cover(card:Card){
  return card.source.includes('在线')||networkCovers.value
    ?coverThumbUrl(card.id):PROTOCOL_BASE+'/cached-cover/'+card.id
}
const blocked=computed(()=>store.config?.blockedTags||[])
const traits=computed(()=>mode.value===3?interests(local.value,blocked.value):[])
const muted=ref<string[]>([])
const selected=computed(()=>traits.value.filter(t=>!muted.value.includes(t.field+':'+t.name))
  .map(item=>t('online.'+item.field)+' · '+item.name))
function toggleTrait(key:string){
  muted.value=muted.value.includes(key)?muted.value.filter(k=>k!==key):[...muted.value,key]
}
const suggest=computed(()=>!follow.value&&cloud.value&&mode.value===3&&selected.value.length>0)
const stage=ref(''),elapsed=ref(0)
watch(running,(busy,_,cleanup)=>{
  if(!busy){stage.value='';return}
  const start=performance.now()
  elapsed.value=0
  const clock=window.setInterval(()=>{elapsed.value=Math.floor((performance.now()-start)/1000)},1000)
  cleanup(()=>clearInterval(clock))
},{flush:'sync'})
let sequence=0
let cancel:(()=>void)|undefined
function stop(){
  sequence++
  cancel?.();cancel=undefined
  if(running.value){
    const turn=turns.value[turns.value.length-1]
    if(turn){turn.answer='已停止';turn.failed=true}
  }
  running.value=false
}
function reset(){
  stop()
  independent()
  muted.value=[]
  input.value=''
  turns.value=[]
  cloud.value=mode.value!==0
  semantic.value=false
  networkCovers.value=hasLocal.value
  nextTick(()=>feed.value?.scrollTo(0,0))
}
watch([mode,epoch,settings,preferences,keysReset,rebuilt],reset,{flush:'sync'})
watch(switching,v=>{if(v)reset()},{flush:'sync'})
watch([uid,scope],()=>{
  muted.value=[]
  turns.value=[]
  independent()
},{flush:'sync'})
watch([epoch,rebuilt],()=>{uid.value='';scope.value='all'},{flush:'sync'})
watch([cloud,semantic,exclude,muted,blocked],independent,{flush:'sync'})
let loading:Promise<void>|undefined
function ensureLibrary(){
  if(!archive.value)loading??=refreshLibrary().finally(()=>{loading=undefined})
  return loading
}
let readingSnapshot=false
watch(revision,()=>{
  // Initial asynchronous load is awaited before capture, not a mid-search edit.
  if(running.value&&readingSnapshot)stop()
  independent()
  if(uid.value&&!archive.value?.accounts[uid.value])uid.value=''
  const hidden=new Set(archive.value?.hidden)
  if(!hidden.size)return
  turns.value=turns.value.filter(turn=>!(turn.similar&&hidden.has(turn.similar.id))
    &&!turn.cards.some(card=>card.source==='本地'&&hidden.has(card.id)))
},{flush:'sync'})
onBeforeUnmount(stop)
onMounted(()=>{void ensureLibrary()})
function card({book,reason,remote,matched,similarity}:Result):Card{
  const why=reason||(similarity!=null?'向量相似度 '+similarity.toFixed(2):matched.join(' · '))
  return {id:book.id,title:book.alias||book.title,author:book.author,source:remote?'在线':'本地',why}
}
async function send(question=input.value,similar?:Card,again=false){
  const prior=thread.value
  const last=prior[prior.length-1]
  if(again&&(!last||mode.value!==3||!cloud.value))return
  question=again?last.text:question.trim()||(suggest.value?t('online.suggest'):'')
  if(!question||running.value||switching.value)return
  const previous=similar?[]:again?prior.slice(0,-1):follow.value?prior:[]
  const skip=again?[...skipped,...batchIds].slice(-200):[]
  if(!again&&!previous.length)independent()
  if(!similar)saveRecent([question,...recent.value.filter(q=>q!==question)].slice(0,10))
  const ticket=++sequence
  const check=()=>{if(ticket!==sequence)throw Error('cancelled')}
  const traits=selected.value
  readingSnapshot=false
  running.value=true
  stage.value='准备检索'
  if(!again&&!similar)input.value=''
  const kind=again?'batch':previous.length?'follow':undefined
  turns.value=[...turns.value.slice(-9),{question,similar,kind,answer:'正在查找…',cards:[]}]
  const turn=turns.value[turns.value.length-1]!
  try{
    await nextTick()
    check()
    if(feed.value)feed.value.scrollTop=feed.value.scrollHeight
    await ensureLibrary()
    check()
    if(!archive.value&&(hasLocal.value||exclude.value||mode.value===3))throw Error('archive')
    readingSnapshot=true
    if(JSON.stringify(traits)!==JSON.stringify(selected.value))throw Error('traits')
    const items=mode.value===1?[]:local.value
    const known=new Set<number>()
    if(mode.value!==0&&exclude.value){
      for(const [id,book] of Object.entries(archive.value?.comics||{})){
        if(Object.values(book.sources).some(s=>s.favorite?.confirmed))known.add(Number(id))
      }
    }
    const search=mobileSearch({
      question,previous,traits,items,known,skip,blocked:[...blocked.value],
      local:hasLocal.value,online:mode.value!==0,excludeKnown:exclude.value,
      cloud:cloud.value,semantic:semantic.value,similar:similar?.id,again,check,
      progress(value,terms){
        check()
        stage.value=value
        if(terms)turn.criteria='检索 '+terms.join(' / ')
      },
    })
    cancel=search.cancel
    const {hits,notes,ai}=await search.run()
    check()
    const complete=hits.length>0&&!notes.length
    if(hasLocal.value&&!items.length)notes.push(Object.keys(archive.value?.comics||{}).length
      ?(uid.value||scope.value!=='all'?'当前范围暂无可见且已确认的作品':'总览中暂无可见且已确认的作品')
      :'请先在书架导入收藏总览')
    if(complete&&ai){
      thread.value=[...previous,remember(question,hits)].slice(-3)
      skipped=skip
      batchIds=hits.map(hit=>hit.book.id)
      follow.value=previous.length>0
    }
    // Never let degraded results become the referent of “第 2 本”.
    if(!complete&&(again||previous.length)){
      notes.push(again?'未换新，保留上批书单':'追问未完成，保留原书单')
    }else turn.cards=hits.map(card)
    turn.failed=!complete
    turn.answer=[...notes,turn.cards.length?'找到 '+turn.cards.length+' 部作品':notes.length?'':'暂无匹配作品'].filter(Boolean).join('。')
  }catch(e){
    if(ticket!==sequence)return
    turn.answer=message(e)+(again?'，保留上批书单':previous.length?'，保留原书单':'')
    turn.failed=true
  }finally{
    if(ticket===sequence){
      running.value=false
      cancel=undefined
      readingSnapshot=false
      await nextTick()
      const area=feed.value
      const latest=area?.querySelector('article:last-child')
      if(ticket===sequence&&area&&latest){
        area.scrollTop+=latest.getBoundingClientRect().top-area.getBoundingClientRect().top
      }
    }
  }
}
function retry(turn:Entry){
  if(turn.kind==='batch'&&thread.value.length)void send('',undefined,true)
  else {
    if(turn.kind==='follow')follow.value=true
    void send(turn.question,turn.similar)
  }
}
</script>
<template>
<section class="ai ref-page" :class="{idle:!turns.length}">
<div class="tools"><span>{{cloud?settings.profiles[settings.provider].model:'普通检索'}}</span><button @click="reset"><PhArrowCounterClockwise/> 新对话</button></div>
<nav><button v-for="(name,i) in modes" :key="name" :class="{selected:mode===i}" @click="mode=i">{{name}}</button></nav>
<div ref="feed" class="feed">
<ModelSettings/>
<details v-if="mode!==1" class="range">
<summary>{{mode===3?'偏好来源':'本地范围'}} · {{archive?.accounts[uid]?.username||'全部账号'}} · {{t('libraryUI.'+scope)}} · {{local.length}} 本</summary>
<div class="options">
<select v-model="uid" :disabled="running" aria-label="检索来源账号">
<option value="">全部账号</option>
<option v-for="(a,id) in archive?.accounts" :key="id" :value="String(id)">{{a.username}} · {{id}}</option>
</select>
<select v-model="scope" :disabled="running" aria-label="收藏范围">
<option v-for="value in ['all','unique','duplicates']" :key="value" :value="value">{{t('libraryUI.'+value)}}</option>
</select></div>
</details>
<div v-if="traits.length&&cloud" class="options">
<small>随提问发送的偏好</small>
<label v-for="t in traits" :key="t.field+t.name"><input type="checkbox" :disabled="running"
 :checked="!muted.includes(t.field+':'+t.name)" @change="toggleTrait(t.field+':'+t.name)"/>{{t.name}}</label>
</div>
<div v-if="!turns.length" class="welcome">
<PhSparkle :size="38" weight="duotone"/><h3>{{modes[mode]}} · 想找什么？</h3>
<p>{{guides[mode]}}</p>

</div>
<article v-for="(turn,i) in turns" :key="i">
<p class="question"><span v-if="turn.kind">{{turn.kind==='batch'?'换一批':'追问'}} · </span>{{turn.question}}</p><small v-if="turn.criteria">{{turn.criteria}}</small><p>{{turn.answer}}</p>
<div class="hit" v-for="card in turn.cards" :key="card.id">
<button @click="emit('navigate','detail',{comicId:card.id,title:card.title})">
<span class="poster"><span>JM<br>{{card.id}}</span>
<img :key="cover(card)" :src="cover(card)" alt="" loading="lazy" decoding="async" @error="($event.target as HTMLImageElement).hidden=true"/></span>
<span class="description"><b>{{card.title}}</b><small>JM{{card.id}} · {{card.author}} · {{card.source}}</small>
<small>{{card.why}}</small></span></button>
<button v-if="card.source.includes('本地')" :disabled="running" @click="send('相似 · '+card.title,card)">找相似</button>
</div>
<button v-if="turn.failed&&i===turns.length-1&&(!turn.kind||thread.length)" :disabled="running" @click="retry(turn)">重试</button>
</article>
</div>
<footer>
<div v-if="thread.length&&!running" class="thread options">
<button type="button" :aria-pressed="follow" @click="follow=!follow">{{follow?'改为独立提问':'继续追问'}}</button>
<button v-if="mode===3&&!follow" type="button" @click="send('',undefined,true)">换一批</button>
<small>{{follow?'将关联上轮书单':'当前为独立提问'}}</small>
</div>
<div v-if="running" class="progress" role="status"><span>{{stage}}</span><span>{{elapsed}} 秒</span></div>
<div class="options"><label><input type="checkbox" v-model="cloud" :disabled="running"/>云端 AI</label>
<label v-if="mode===0||mode===2"><input type="checkbox" v-model="semantic" :disabled="running"/>向量</label>
<label v-if="mode!==0"><input v-model="exclude" type="checkbox" :disabled="running"/>排除在线已收藏</label>
<label v-if="mode===0||mode===2"><input v-model="networkCovers" type="checkbox"/>联网补封面</label></div>
<small>{{mode?(cloud?'检索词发往站内，缺密钥时直搜原文。':'原文发往站内。'):''}}{{cloud?'发送提问、候选资料及已授权字段，追问附上文，最多 '+(mode===2?4:2)+' 次聊天，可能计费。':'未开启聊天模型。'}}{{semantic?'向量服务会收到问题。':''}}</small>
<form @submit.prevent="send()"><input v-model="input" maxlength="700" :placeholder="follow?'继续追问':'输入关键词或问题'" />
<button v-if="running" type="button" @click="stop">停止</button><button v-else aria-label="发送" :disabled="!input.trim()&&!suggest"><PhArrowUp :size="20"/></button></form>
</footer>
<section v-if="!turns.length" class="recent">
<div class="recent-head"><strong>最近提问</strong><button v-if="recent.length" @click="saveRecent([])">清空</button></div>
<div class="recent-list">
<small v-if="!recent.length">暂无记录，仅在本机保留最近 10 条提问</small>
<button v-for="q in recent" :key="q" @click="send(q)"><PhArrowCounterClockwise :size="16"/><span>{{q}}</span></button>
</div>
</section>
</section>
</template>
<style scoped>
.ai{height:100%;display:flex;flex-direction:column;padding-bottom:0;font-size:14px;overflow-wrap:anywhere}
.tools span{max-width:60%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.tools{display:flex;justify-content:space-between;margin:0 0 7px;color:var(--m-accent, #b64616)}
nav,.options,form,.hit{display:flex;align-items:center;gap:7px}
nav{background:var(--m-panel, #f4f4f6);border-radius:14px;padding:4px}
nav button{flex:1;font-weight:600;padding:7px 0;white-space:nowrap;font-size:13px}
nav .selected,.question{background:var(--ui-tint, var(--m-panel, #ffede2));color:var(--m-accent, #a2390d);border-radius:12px}
nav .selected{box-shadow:inset 0 0 0 1px var(--m-accent)}
.feed{flex:1;min-height:0;overflow-y:auto;overscroll-behavior:contain;padding:6px 0 16px}
.idle .feed{flex:none;max-height:36%;padding-bottom:0}
.idle .feed:has(fieldset){max-height:67%}
.idle .feed:has(fieldset) .welcome{display:none}
.welcome{text-align:center;margin:clamp(5px,5vh,52px) auto 12px}
.welcome h3,.welcome p{margin:5px 0}
.welcome p{font-size:13px;color:var(--m-muted, #737987)}
.idle footer{border:0}
.recent{margin-top:16px;display:flex;flex-direction:column;min-height:0;flex:1}
.recent-head,.recent-list button{display:flex;align-items:center;gap:10px}
.recent-head{justify-content:space-between;padding:4px 6px}
.recent-head button{color:var(--m-accent, #a2390d);padding:5px}
.recent-list{overflow-y:auto;overscroll-behavior:contain;min-height:0;padding:0 6px}
.recent-list button{min-height:44px;width:100%;text-align:left;border-bottom:1px solid var(--m-line, #eee)}
.recent-list button span{overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.recent-list svg{color:var(--m-muted, #737987);flex:none}
@media(max-height:560px){.idle .welcome{display:none}.idle .feed{max-height:25%}.recent{margin-top:4px}.ai .tools{margin-bottom:0}}
.welcome svg,.hit button+button{color:var(--m-accent, #e76a30)}
.question{margin-left:auto;width:fit-content;max-width:88%;padding:9px 14px;white-space:pre-wrap}
.hit{border:1px solid var(--m-line, #e0e1e6);border-radius:14px;padding:12px;margin:8px 0}
.hit button:first-child{display:flex;align-items:center;gap:12px;flex:1;text-align:left;min-width:0}
.description{min-width:0}
.poster{position:relative;display:grid;place-items:center;flex:none;width:clamp(64px,19vw,92px);aspect-ratio:3/4;border-radius:9px;overflow:hidden;background:var(--m-panel, #f4f4f6);color:var(--m-muted, #737987);font-size:12px;text-align:center}
.poster img{position:absolute;inset:0;width:100%;height:100%;object-fit:cover}
small{display:block;color:var(--m-muted, #737987);font-size:12px}
.range{margin:4px 0 8px;font-size:13px}
.range summary{padding:6px 0}
.range select{max-width:55%;padding:6px;border-radius:8px;background:var(--m-panel, #f4f4f6);color:inherit}
.thread{margin-bottom:6px}
.thread button{border:1px solid var(--m-accent);border-radius:12px;padding:5px 10px}
.thread button[aria-pressed=true]{background:var(--ui-tint, var(--m-panel, #ffede2));color:var(--m-accent, #a2390d)}
.progress{display:flex;align-items:center;justify-content:space-between;gap:8px;padding:6px 0 9px;font-size:13px;font-variant-numeric:tabular-nums}
.progress span:last-child{white-space:nowrap;opacity:.75}
footer{padding-top:5px;border-top:1px solid var(--m-line, #eee)}
.options{font-size:12px;flex-wrap:wrap}
form{margin-top:6px;background:var(--m-panel, #f4f4f6);padding:5px;border-radius:24px}
form input{min-width:0;flex:1;border:0;background:none;color:inherit;padding:6px 10px;font-size:16px}
form button{display:grid;place-items:center;border-radius:22px;background:var(--ui-primary, #cc4a12);color:var(--ui-on-primary, white);width:40px;height:38px}
</style>
