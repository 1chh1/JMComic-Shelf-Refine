<script setup lang="ts">
import { useTabSwipe } from '../usePagerSwipe'
import NovelScreen from './NovelScreen.vue'
import {computed,ref,onMounted,watch,nextTick} from 'vue'
import {PhPlay,PhArrowClockwise} from '@phosphor-icons/vue'
import {commands,type GetWeeklyInfoRespData} from '../../bindings'
import {filterRanking,hideHanman} from '../rankingFilter'
import {useStore} from '../../store'
import {coverThumbUrl} from '../../reader/protocol'
import {listLocalHistory} from '../../reader/history'
import {WEEKLY_TYPES,WEEKLY_DAYS,todayWeekday} from '../../weeklySerial'
import {useI18n} from '../../i18n'
import {useRootBack,type ScreenTarget,type MobileScreen} from '../useNavStack'
import FollowingScreen from './FollowingScreen.vue'
import ComicGrid from '../components/ComicGrid.vue'
import ComicGridCard from '../components/ComicGridCard.vue'
import MobilePager from '../components/MobilePager.vue'
import {useScreenScroll} from '../useScrollHost'
type Item={id:number;name:string;author:string;tags?:string[];isFavorite?:boolean;is_favorite?:boolean}
type Batch={items:Item[];pages:number}
defineProps<{active:boolean}>()
const emit=defineEmits<{navigate:[screen:MobileScreen,target?:ScreenTarget];login:[]}>()
const store=useStore(),{t}=useI18n(),{scrollToTop}=useScreenScroll()
// 展示顺序独立于推荐池和接口使用的榜单编号。
// 保留推荐池使用的原编号，最近更新单独请求，不进入推荐池。
const ranks = [
 {id:3,label:'ranking.tabWeekly'},
 {id:4,label:'ranking.recent'},
 {id:0,label:'ranking.day'},
 {id:1,label:'ranking.week'},
 {id:2,label:'ranking.month'},
]
const tab=ref(0),rank=ref(3),page=ref(1),day=ref(todayWeekday()),kind=ref('all')
const info=ref<GetWeeklyInfoRespData>(),topic=ref(''),period=ref('')
const pools=ref<Record<number,Item[]>>({}),result=ref<Batch>(),loading=ref(false),error=ref(''),batch=ref(0)
const orders:Record<number,string>={0:'mv_t',1:'mv_w',2:'mv_m',4:'mr'}
const latest=computed(()=>listLocalHistory()[0])
let seq=0
const following=ref(false)
const novel=ref(false)
const selectedTab=computed(()=>following.value?4:novel.value?3:tab.value)
useTabSwipe('discover',selectedTab,5,select)
const feedView=ref<InstanceType<typeof FollowingScreen>>()
useRootBack('discover',()=>{
 if(following.value)following.value=false
 else if(novel.value)novel.value=false
 else return false
 void nextTick(scrollToTop)
 return true
})
function open(c:Item){emit('navigate','detail',{comicId:c.id,title:c.name})}
function allowed(c:Item){
 const text=[c.name,c.author,...(c.tags||[])].join(' ').toLowerCase()
 return !(store.config?.blockedTags||[]).some(x=>x.trim()&&text.includes(x.toLowerCase()))
}
function unique(list:Item[]){return [...new Map(list.filter(allowed).map(c=>[c.id,c])).values()]}
function pool(k:number){
 return filterRanking(pools.value[k]||[],orders[k]??'weekly',hideHanman.value)
}
const hero=computed(()=>unique(pools.value[3]?.length?pools.value[3]:pool(1)).slice(0,4))
const suggested=computed(()=>{
 const known=new Set(hero.value.map(c=>c.id))
 const queues=[0,1,3,2].map(k=>pool(k).filter(c=>allowed(c)&&!c.isFavorite&&!c.is_favorite&&!known.has(c.id)))
 const out:Item[]=[]
 for(let i=0;i<Math.max(...queues.map(a=>a.length));i++)for(const q of queues){
  const c=q[i];if(c&&!known.has(c.id)){known.add(c.id);out.push(c)}
 }
 return out
})
const pageItems=computed(()=>result.value?.items||[])
const filtered=computed(()=>tab.value===1
 ?filterRanking(pageItems.value,orders[rank.value]??'weekly',hideHanman.value)
 :pageItems.value)
const hiddenCount=computed(()=>pageItems.value.length-filtered.value.length)
const rows=computed(()=>tab.value===0?suggested.value.slice(batch.value*12,batch.value*12+12):unique(filtered.value))
watch(hideHanman,()=>{batch.value=0})
async function ranking(index:number,p:number):Promise<Batch>{
 const r=await commands.getRanking('0',orders[index],p)
 if(r.status==='error')throw Error()
 return {items:r.data.content,pages:Math.max(1,Math.ceil(r.data.total/80))}
}
async function weekly(run:number,p:number):Promise<Batch>{
 if(!info.value){
  const r=await commands.getWeeklyInfo()
  if(run!==seq||r.status==='error')throw Error()
  const categories=r.data.categories.filter(c=>c.id?.trim()).map(c=>({
   ...c,title:c.time?.trim()||c.title?.trim()||`期次（${c.id}）`
  }))
  const types=r.data.type.filter(v=>v.id?.trim())
  // 兼容简繁标题和旧接口唯一无标题的默认项，保留原始查询 ID。
  const unnamed=types.filter(v=>!v.title?.trim())
  const primary=types.find(v=>/^每[周週]必看$/.test(v.title?.trim()))??
   (unnamed.length===1?unnamed[0]:undefined)
  const type=(primary?[primary,...types.filter(v=>v!==primary)]:types).map(v=>({
   ...v,title:v===primary?'每周必看':v.title?.trim()||`类型（${v.id}）`
  }))
  if(!categories.length||!type.length)throw Error()
  topic.value=categories[0].id
  period.value=type[0].id
  info.value={categories,type}
 }
 if(!topic.value||!period.value)throw Error()
 const r=await commands.getWeekly(topic.value,period.value)
 if(r.status==='error')throw Error()
 return {items:r.data.list.slice((p-1)*40,p*40),pages:Math.max(1,Math.ceil(r.data.list.length/40))}
}
async function load(p=1,force=false){
 const run=++seq,mode=tab.value,key=rank.value
 error.value='';loading.value=true;result.value=undefined;page.value=p
 if(mode!==0)scrollToTop()
 try{
  if(mode===0){
   batch.value=0
   if(force){info.value=undefined;pools.value={}}
   const tasks=[0,3].map(async j=>{
    if(pools.value[j]?.length)return
    const r=j===3?await weekly(run,1):await ranking(j,1)
    if(run===seq)pools.value[j]=r.items
   })
   await Promise.allSettled(tasks)
   if(run!==seq)return
   if((!hero.value.length||!pools.value[0]?.length)&&!pools.value[1]?.length){const fallback=await ranking(1,1);if(run!==seq)return;pools.value[1]=fallback.items}
   if(!Object.values(pools.value).some(items=>items.length))throw Error()
   return
  }
  let data:Batch
  if(mode===2){
   const r=await commands.getSerialization(kind.value,day.value,p)
   if(r.status==='error')throw Error()
   data={items:r.data.list,pages:Math.max(1,Math.ceil(r.data.total/40))}
  }else{
   data=key===3?await weekly(run,p):await ranking(key,p)
   if(run===seq&&p===1&&key!==4)pools.value[key]=data.items
  }
  if(run===seq)result.value=data
 }catch{if(run===seq)error.value='加载失败，请重试或切换右上角线路'}
 finally{if(run===seq)loading.value=false}
}
function select(n:number){
 following.value=n===4
 if(!following.value)novel.value=n===3
 void nextTick(scrollToTop)
 if(following.value||novel.value)return
 tab.value=n;void load()
}
function next(){batch.value=(batch.value+1)%Math.max(1,Math.ceil(suggested.value.length/12))}
watch(()=>store.userProfile?.uid,()=>{pools.value={};void load()})
onMounted(()=>void load())
</script>
<template>
<section class="ref-page">
<div class="discover-tabs discovery-tabs">
  <button v-for="(name,n) in ['推荐','排行榜','连载','小说','关注的作品']" :key="name"
    :class="{active:selectedTab===n}" :aria-pressed="selectedTab===n" @click="select(n)">{{name}}</button>
  <button v-if="selectedTab!==3" class="refresh" aria-label="刷新" :disabled="following ? !feedView?.canRefresh : loading"
    @click="following ? feedView?.refresh() : load(page,true)"><PhArrowClockwise :size="19"/></button>
</div>
<FollowingScreen v-if="following" ref="feedView" feed :active="active" @navigate="(s,target)=>emit('navigate',s,target)" @login="emit('login')"/>
<NovelScreen v-else-if="novel" embedded @navigate="(s,target)=>emit('navigate',s,target)"/>
<template v-else>
<template v-if="tab===0">
<div v-if="hero.length" class="heroes">
<button v-for="(item,k) in hero" :key="item.id" class="feature" @click="open(item)">
<img :src="coverThumbUrl(item.id,560)" alt="" @error="($event.target as HTMLImageElement).hidden=true"/>
<div><small>本周精选　{{k+1}} / {{hero.length}}</small><strong>{{item.name}}</strong><span>{{item.author}}</span></div>
</button></div>
<template v-if="latest"><div class="ref-title"><h2>继续阅读</h2><button @click="emit('navigate','history')">查看历史 ›</button></div>
<button class="resume" @click="store.openReader({comicId:latest.comicId,chapterIndex:latest.chapter})">
<img :src="coverThumbUrl(latest.comicId)" alt=""/><div><b>{{latest.comicTitle}}</b><span>{{latest.chapterTitle||'第 '+(latest.chapter+1)+' 话'}}</span></div><PhPlay weight="fill" :size="21"/></button></template>
<div class="ref-title"><h2>今日推荐</h2><button v-if="suggested.length>12" @click="next">换一批 ↻</button></div>
</template>
<template v-if="tab===1">
<div class="ref-chips rank-options"><button v-for="item in ranks" :key="item.id" :class="{active:rank===item.id}" @click="rank=item.id;load()">{{t(item.label)}}</button></div>
<div v-if="rank===3&&info" class="ref-pair"><select v-model="topic" class="ref-field" @change="load()"><option v-for="c in info.categories" :key="c.id" :value="c.id">{{c.title}}</option></select><select v-model="period" class="ref-field" @change="load()"><option v-for="v in info.type" :key="v.id" :value="v.id">{{v.title}}</option></select></div>
</template>
<template v-if="tab===2">
<div class="ref-chips"><button v-for="v in WEEKLY_TYPES" :key="v.value" :class="{active:kind===v.value}" @click="kind=v.value;load()">{{t(v.labelKey)}}</button></div>
<div class="ref-chips days"><button v-for="d in WEEKLY_DAYS" :key="d.date" :class="{active:day===d.date}" @click="day=d.date;load()">{{t(d.labelKey).slice(-1)}}</button></div>
</template>
<p v-if="hiddenCount" role="status">{{t('ranking.hiddenHanman',{count:hiddenCount})}}</p>
<ComicGrid v-if="rows.length"><ComicGridCard v-for="(c,k) in rows" :key="c.id" :image="coverThumbUrl(c.id)" :author="c.author" :title="c.name" :eager="k<6" @select="open(c)"/></ComicGrid>
<div v-else-if="hiddenCount && !filtered.length" class="ref-empty">{{t('ranking.filteredPage')}}</div>
<div v-else class="ref-empty">{{loading?'正在加载…':error||(tab===1&&rank===0?'日榜暂无数据，可切换周榜或稍后刷新':'暂无可显示的作品')}}<br/><button v-if="!loading" class="ref-primary" @click="load(page,true)">重新加载</button></div>
<MobilePager v-if="tab!==0&&result" :page="page" :page-count="result.pages" @update:page="load"/>
</template></section></template>
