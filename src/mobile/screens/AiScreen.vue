<script setup lang="ts">
import {computed,nextTick,onBeforeUnmount,onMounted,ref,watch} from 'vue'
import {PhSparkle,PhArrowUp,PhArrowCounterClockwise} from '@phosphor-icons/vue'
import {useStore} from '../../store'
import {coverThumbUrl,PROTOCOL_BASE} from '../../reader/protocol'
import {commands} from '../../bindings'
import {keywords,parse,type Book} from '../../ai/search'
import {embedding,preferences} from '../../ai/vectors'
import {transport} from '../../ai/transport'
import {books,chat,chatConfig,indexCall,inspect,message} from '../models'
import {epoch,switching} from '../accounts'
import {archive,refreshLibrary,revision,rebuilt} from '../library'
import type {DetailTarget} from '../useNavStack'
import ModelSettings from '../components/ModelSettings.vue'

const emit=defineEmits<{navigate:[screen:'detail',target:DetailTarget]}>()
const modes=['本地','在线','综合','个性推荐']
const guides=['从收藏总览找作品，支持别名、备注和标签','输入关键词，到站内寻找作品','合并总览和站内结果，同一编号只显示一次','输入作者、标签或主题，寻找未收藏作品']
type Card={id:number;title:string;author:string;source:string;why:string}
type Turn={question:string;answer:string;cards:Card[];similar?:Card;failed?:boolean;term?:string}
const turns=ref<Turn[]>([]),mode=ref(0),input=ref(''),running=ref(false),exclude=ref(true)
const cloud=ref(false),semantic=ref(false),feed=ref<HTMLElement>()
const local=computed(()=>books())
const store=useStore()
const networkCovers=ref(false)
const recent=ref<string[]>([])
const historyKey=computed(()=>'mobile.ai.questions.v1.'+(store.userProfile?.uid||'guest'))
watch(historyKey,key=>{
  recent.value=[]
  try{
    const rows:unknown=JSON.parse(localStorage.getItem(key)||'[]')
    if(Array.isArray(rows))recent.value=rows.filter(q=>typeof q==='string'&&q.trim()&&q.length<=400).slice(0,10)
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
function reset(){stop();input.value='';turns.value=[];cloud.value=semantic.value=networkCovers.value=false;nextTick(()=>feed.value?.scrollTo(0,0))}
watch([mode,epoch,chat,preferences],reset,{flush:'sync'})
watch(switching,v=>{if(v)reset()},{flush:'sync'})
watch(rebuilt,reset)
watch(revision,()=>{if(running.value)stop()})
onBeforeUnmount(stop)
onMounted(()=>{if(!archive.value)void refreshLibrary()})
function localCard(b:Book,why:string):Card{
  return {id:b.id,title:b.alias||b.title,author:b.author,source:'本地',why}
}
async function site(term:string){
  let timer:number|undefined
  try{
    const reply=await Promise.race([commands.search(term,1,'Latest',null,null),new Promise<never>((_,reject)=>{
      timer=window.setTimeout(()=>reject(Error('timeout')),25000)
    })])
    if(reply.status==='error')throw Error('network')
    return 'Comic' in reply.data?[reply.data.Comic]:reply.data.SearchResult.content
  }finally{clearTimeout(timer)}
}
async function send(question=input.value,similar?:Card){
  question=question.trim()
  if(!question||running.value||switching.value)return
  if(!similar)saveRecent([question,...recent.value.filter(q=>q!==question)].slice(0,10))
  const ticket=++sequence,active=()=>ticket===sequence
  const previous=turns.value.filter(t=>t.term&&!t.similar).slice(-2)
  const last=previous[previous.length-1]
  const items=local.value,owned=new Set(Object.entries(archive.value?.comics||{})
    .filter(([,book])=>Object.values(book.sources).some(source=>source.favorite?.confirmed))
    .map(([id])=>Number(id)))
  const found=new Map<number,Card>(),notes:string[]=[]
  const intent=mode.value,online=intent!==0&&!similar,hide=exclude.value||intent===3
  const useChat=cloud.value&&!similar,useVector=semantic.value&&[0,2].includes(intent)
  input.value='';running.value=true
  turns.value=[...turns.value.slice(-9),{question,similar,answer:'正在查找…',cards:[]}]
  const turn=turns.value[turns.value.length-1]!
  await nextTick()
  if(!active())return
  if(feed.value)feed.value.scrollTop=feed.value.scrollHeight
  try{
    const follow=question.match(/^(?:再找|其中|只看|限定|还有|再来|换一批|更多)[，,、\s]*(.*)$/)
    let term=follow&&last?last.term!:question
    const refine=follow?.[1]?.trim()
    if(useChat){
      const runner=transport(chatConfig())
      cancel=runner.cancel
      try{
        const response=await runner.ask('从连续提问提取一个站内检索短语，保留追问的主题。只输出 JSON {"term":"关键词"}，不得生成作品和编号。',JSON.stringify([...previous.map(t=>t.question),question]))
        if(!active())return
        const result=parse(response.text)
        if(typeof result.term!=='string'||!result.term.trim()||result.term.length>64)throw Error('format')
        term=result.term.trim()
      }catch(e){if(!active())return;notes.push(message(e)+'，沿用普通检索')}
    }
    turn.term=term
    if(!online||intent===2){
      const origin=similar&&items.find(b=>b.id===similar.id)
      if(similar||useVector){
        try{
          const index=await inspect('inspect')
          if(!active())return
          if(!index)throw Error('missing')
          const {keys,spec}=index
          const source=similar?keys.find(k=>k.startsWith(similar.id+':')):undefined
          if(similar&&!source)throw Error('stale')
          const runner=embedding({...preferences.value,...spec})
          cancel=runner.cancel
          const vectors=similar?undefined:(await runner.embed([term])).vectors
          if(!active())return
          const hits=await indexCall<[string,number][]>(similar?'similar':'query',spec,{keys,source,vectors})
          if(!active())return
          const byId=new Map(items.map(b=>[b.id,b]))
          for(const [key,score] of hits.slice(0,12)){
            const b=byId.get(Number(key.split(':')[0]))
            if(b)found.set(b.id,localCard(b,'向量相似度 '+score.toFixed(2)))
          }
        }catch(e){if(!active())return;notes.push(message(e)+'，改用关键词')}
      }
      const query=origin?[origin.author,...origin.tags,...origin.custom].join(' '):term
      for(const {book,matched} of keywords(items,query)){
        if(book.id===similar?.id||found.has(book.id))continue
        if(refine&&!useChat&&!keywords([book],refine).length)continue
        found.set(book.id,localCard(book,'匹配 '+matched.slice(0,3).join('、')))
      }
    }
    if(online){
      try{
        const rows=await site(refine&&!useChat?term+' '+refine:term)
        if(!active())return
        const shown=new Set(turns.value.flatMap(t=>t.cards.map(c=>c.id)))
        const authors=new Set(items.map(b=>b.author).filter(Boolean))
        const tags=new Set(items.flatMap(b=>b.tags))
        const weight=(b:typeof rows[number])=> (authors.has(Array.isArray(b.author)?b.author.join('、'):b.author)?3:0)
          +(b.tags||[]).filter(tag=>tags.has(tag)).length
        if(intent===3)rows.sort((a,b)=>weight(b)-weight(a))
        for(const row of rows){
          if(!Number.isSafeInteger(row.id)||row.id<1)continue
          const hit=found.get(row.id)
          if(hit){if(hit.source==='本地')hit.source='本地 · 在线';continue}
          if(hide&&(owned.has(row.id)||('isFavorite' in row?row.isFavorite:row.is_favorite)))continue
          if(intent===3&&shown.has(row.id))continue
          const author=Array.isArray(row.author)?row.author.join('、'):row.author
          const shared=authors.has(author)
          const common=(row.tags||[]).filter(tag=>tags.has(tag)).slice(0,3)
          found.set(row.id,{id:row.id,title:row.name,author,source:'在线',why:intent===3?
            (shared?'与收藏同作者 · '+author:common.length?'收藏中也有标签 · '+common.join('、'):'符合所选主题「'+term+'」'):'站内匹配「'+term+'」'})
        }
      }catch(e){if(!active())return;notes.push('站内'+message(e))}
    }
    if(!active())return
    turn.cards=[...found.values()].slice(0,40)
    turn.failed=!!notes.length||!turn.cards.length
    turn.answer=[...notes,turn.cards.length?(similar?'按本机资料找到 ':('按「'+term+'」找到 '))+turn.cards.length+' 部作品':!online&&!items.length?'请先在书架导入收藏总览':'没有新匹配，试试更短的关键词'].join('。')
  }catch(e){if(active()){turn.answer=message(e);turn.failed=true}}
  finally{if(active()){running.value=false;cancel=undefined}}
}
function retry(turn:Turn){turns.value=turns.value.slice(0,turns.value.indexOf(turn));void send(turn.question,turn.similar)}
</script>
<template>
<section class="ai ref-page" :class="{idle:!turns.length}">
<div class="tools"><button @click="reset"><PhArrowCounterClockwise/> 新对话</button></div>
<nav><button v-for="(name,i) in modes" :key="name" :class="{selected:mode===i}" @click="mode=i">{{name}}</button></nav>
<div ref="feed" class="feed">
<ModelSettings/>
<div v-if="!turns.length" class="welcome">
<PhSparkle :size="38" weight="duotone"/><h3>{{modes[mode]}} · 想找什么？</h3>
<p>{{guides[mode]}}</p>

</div>
<article v-for="(turn,i) in turns" :key="i">
<p class="question">{{turn.question}}</p><p>{{turn.answer}}</p>
<div class="hit" v-for="card in turn.cards" :key="card.id">
<button @click="emit('navigate','detail',{comicId:card.id,title:card.title})">
<span class="poster"><span>JM<br>{{card.id}}</span>
<img :key="cover(card)" :src="cover(card)" alt="" loading="lazy" decoding="async" @error="($event.target as HTMLImageElement).hidden=true"/></span>
<span class="description"><b>{{card.title}}</b><small>JM{{card.id}} · {{card.author}} · {{card.source}}</small>
<small>{{card.why}}</small></span></button>
<button v-if="card.source.includes('本地')" :disabled="running" @click="send('相似 · '+card.title,card)">找相似</button>
</div>
<button v-if="turn.failed" :disabled="running" @click="retry(turn)">重试</button>
</article>
</div>
<footer>
<div class="options"><label><input type="checkbox" v-model="cloud" :disabled="running"/>云端解析</label>
<label v-if="mode===0||mode===2"><input type="checkbox" v-model="semantic" :disabled="running"/>向量</label>
<label v-if="mode===1||mode===2"><input v-model="exclude" type="checkbox" :disabled="running"/>排除在线已收藏</label>
<label v-if="mode===0||mode===2"><input v-model="networkCovers" type="checkbox"/>联网补封面</label></div>
<small>{{mode?'关键词发往站内。':'默认本机检索。'}}云端可计费，解析发送最近三次提问，向量仅发送检索词。</small>
<form @submit.prevent="send()"><input v-model="input" maxlength="400" placeholder="输入关键词或问题" />
<button v-if="running" type="button" @click="stop">停止</button><button v-else aria-label="发送" :disabled="!input.trim()"><PhArrowUp :size="20"/></button></form>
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
.tools{display:flex;justify-content:flex-end;margin:0 0 7px;color:#b64616}
nav,.options,form,.hit{display:flex;align-items:center;gap:7px}
nav{background:#f4f4f6;border-radius:14px;padding:4px}
nav button{flex:1;font-weight:600;padding:7px 0;white-space:nowrap;font-size:13px}
nav .selected,.question{background:#ffede2;color:#a2390d;border-radius:12px}
nav .selected{box-shadow:inset 0 0 0 1px #ed7739}
.feed{flex:1;min-height:0;overflow-y:auto;overscroll-behavior:contain;padding:6px 0 16px}
.idle .feed{flex:none;max-height:36%;padding-bottom:0}
.idle .feed:has(fieldset){max-height:67%}
.idle .feed:has(fieldset) .welcome{display:none}
.welcome{text-align:center;margin:clamp(5px,5vh,52px) auto 12px}
.welcome h3,.welcome p{margin:5px 0}
.welcome p{font-size:13px;color:#737987}
.idle footer{border:0}
.recent{margin-top:16px;display:flex;flex-direction:column;min-height:0;flex:1}
.recent-head,.recent-list button{display:flex;align-items:center;gap:10px}
.recent-head{justify-content:space-between;padding:4px 6px}
.recent-head button{color:#a2390d;padding:5px}
.recent-list{overflow-y:auto;overscroll-behavior:contain;min-height:0;padding:0 6px}
.recent-list button{min-height:44px;width:100%;text-align:left;border-bottom:1px solid #eee}
.recent-list button span{overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.recent-list svg{color:#737987;flex:none}
@media(max-height:560px){.idle .welcome{display:none}.idle .feed{max-height:25%}.recent{margin-top:4px}.ai .tools{margin-bottom:0}}
.welcome svg,.hit button+button{color:#e76a30}
.question{margin-left:auto;width:fit-content;max-width:88%;padding:9px 14px;white-space:pre-wrap}
.hit{border:1px solid #e0e1e6;border-radius:14px;padding:12px;margin:8px 0}
.hit button:first-child{display:flex;align-items:center;gap:12px;flex:1;text-align:left;min-width:0}
.description{min-width:0}
.poster{position:relative;display:grid;place-items:center;flex:none;width:clamp(64px,19vw,92px);aspect-ratio:3/4;border-radius:9px;overflow:hidden;background:#f4f4f6;color:#737987;font-size:12px;text-align:center}
.poster img{position:absolute;inset:0;width:100%;height:100%;object-fit:cover}
small{display:block;color:#737987;font-size:12px}
footer{padding-top:5px;border-top:1px solid #eee}
.options{font-size:12px;flex-wrap:wrap}
form{margin-top:6px;background:#f4f4f6;padding:5px;border-radius:24px}
form input{min-width:0;flex:1;border:0;background:none;color:inherit;padding:6px 10px;font-size:16px}
form button{display:grid;place-items:center;border-radius:22px;background:#cc4a12;color:white;width:40px;height:38px}
</style>
