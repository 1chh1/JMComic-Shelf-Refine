<script setup lang="ts">
import {useStore} from '../../store'
import {t} from '../../i18n'
import {computed,ref,watch} from 'vue'
import {PhBookOpen,PhNotePencil,PhSlidersHorizontal} from '@phosphor-icons/vue'
import {archive,owner,normalized,uniqueTags,fault,refreshLibrary,revision,jumpToBook} from '../library'
import {coverThumbUrl} from '../../reader/protocol'
import {useScreenScroll} from '../useScrollHost'
import MobilePager from '../components/MobilePager.vue'
import ArchiveEditor from '../components/ArchiveEditor.vue'
import ArchiveImport from '../components/ArchiveImport.vue'
import type {DetailTarget} from '../useNavStack'
const emit=defineEmits<{navigate:[screen:'detail',target:DetailTarget]}>()
const store=useStore()
const {scrollToTop}=useScreenScroll()
const account=ref(''),query=ref(''),scope=ref('all'),tag=ref(''),sort=ref('rank'),folder=ref(''),official=ref('')
const page=ref(1),editing=ref<number>(),expanded=ref(false),images=ref(true)
const users=computed(()=>Object.keys(archive.value?.accounts||{}))
const hidden=computed(()=>new Set(archive.value?.hidden))
const entries=computed(()=>Object.entries(archive.value?.comics||{}).map(([raw,b])=>{
 const id=Number(raw),note=archive.value?.notes?.[raw]
 const sources=Object.keys(b.sources),confirmed=sources.filter(uid=>b.sources[uid].favorite?.confirmed)
 const u=account.value
 const tags=u?b.sources[u]?.customTags||[]:b.customTags
 const rank=Math.min(Number.MAX_SAFE_INTEGER,...confirmed.filter(k=>!u||u===k).map(k=>b.sources[k].favorite?.rank??-(archive.value?.changes?.[k]?.[raw]?.at||0)))
 const text=normalized(['JM'+id,b.title,note?.alias,note?.description,b.author,...tags,...(b.tags||[])].join('\n'))
 return {id,b,note,sources,confirmed,tags,rank,text}
}))
const selected=computed(()=>entries.value.filter(r=>!account.value||r.sources.includes(account.value)))
const choices=computed(()=>uniqueTags(users.value.filter(uid=>!account.value||uid===account.value).flatMap(uid=>archive.value!.accounts[uid].customTags)).sort())
const officialTags=computed(()=>[...new Set(selected.value.flatMap(r=>r.b.tags||[]))].sort())
const collator=new Intl.Collator('zh-CN',{numeric:true})
const rows=computed(()=>{
 const q=normalized(query.value),u=account.value
 return selected.value.filter(r=>{
   if(hidden.value.has(r.id)!==(scope.value==='hidden'))return false
   if(scope.value==='dupes'&&r.confirmed.length<2)return false
   if(scope.value==='unique'&&(r.sources.length!==1||r.confirmed.length!==1))return false
   if(scope.value==='pending'&&!(u?!r.confirmed.includes(u):r.confirmed.length<r.sources.length))return false
   if(folder.value&&u&&!r.b.sources[u].favorite?.folders.includes(Number(folder.value)))return false
   if(tag.value&&!r.tags.some(s=>normalized(s)===tag.value))return false
   if(official.value&&!r.b.tags?.includes(official.value))return false
   return !q||(/^jm[0-9]+$/.test(q)?'jm'+r.id===q:r.text.includes(q))
 }).sort((a,b)=>{
   const key=sort.value
   if(key==='id')return b.id-a.id
   if(key==='rank')return a.rank-b.rank||b.id-a.id
   const value=(r:typeof a)=>key==='author'?r.b.author:key==='tag'?r.tags[0]||'￿':r.note?.alias||r.b.title
   return collator.compare(value(a),value(b))||a.id-b.id
 })
})
const pages=computed(()=>Math.max(1,Math.ceil(rows.value.length/40)))
const visible=computed(()=>rows.value.slice((page.value-1)*40,page.value*40))
function reset(){editing.value=undefined;account.value=tag.value=folder.value=official.value=query.value='';scope.value='all';sort.value='rank';page.value=1;expanded.value=false;scrollToTop()}
watch(account,()=>{tag.value=folder.value=official.value=''})
watch([account,tag,scope,query,sort,folder,official],()=>page.value=1)
watch(jumpToBook,id=>{
 if(!id)return
 jumpToBook.value=undefined
 reset()
 if(hidden.value.has(id))scope.value='hidden'
 query.value='JM'+id
 editing.value=id
})
watch(pages,n=>page.value=Math.min(n,page.value))
watch(revision,()=>{if(tag.value&&!choices.value.some(x=>normalized(x)===tag.value))tag.value=''})
function turn(n:number){page.value=n;scrollToTop()}
</script>
<template>
<div class="archive81">
 <div class="ref-title"><h2>收藏总览 <small>{{entries.length}}</small></h2>
  <label class="covers81"><input v-model="images" type="checkbox"/>{{t('overview.networkCovers')}}</label>
 </div><ArchiveImport @imported="reset"/>
 <div v-if="fault" class="ref-empty">{{fault}}<br/><button @click="refreshLibrary">重试</button></div>
 <div v-else-if="!entries.length" class="intro81">
  <PhBookOpen :size="32"/><h3>把桌面书架带到手机</h3>
  <p>在桌面端「收藏总览」导出 JSON 档案，传到手机后点上方导入。无须登录各个账号。</p>
  <p>新收藏会自动加入本机总览。已有收藏可在「当前收藏」逐本加入。</p>
 </div>
 <template v-else>
 <input v-model="query" type="search" aria-label="搜索总览" placeholder="书名、别名、简介、作者、标签或 JM 号" class="ref-field"/>
 <div class="ref-pair">
  <select v-model="account" aria-label="来源账号" class="ref-field"><option value="">全部账号 · {{users.length}}</option><option v-for="u in users" :key="u" :value="u">{{owner(u)}}</option></select>
  <button class="filter81" :aria-expanded="expanded" @click="expanded=!expanded"><PhSlidersHorizontal :size="17"/>筛选与排序</button>
 </div>
 <div v-if="expanded" class="options81">
  <select v-if="account" v-model="folder" aria-label="收藏夹" class="ref-field"><option value="">全部收藏夹</option><option v-for="(name,k) in archive?.accounts[account]?.folders" :key="k" :value="String(k)">{{name}}</option></select>
  <div class="ref-pair"><select v-model="tag" aria-label="自定义标签" class="ref-field"><option value="">自定义标签</option><option v-for="v in choices" :key="v" :value="normalized(v)">{{v}}</option></select>
  <select v-model="official" aria-label="官方标签" class="ref-field"><option value="">官方标签</option><option v-for="v in officialTags" :key="v" :value="v">{{v}}</option></select></div>
  <select v-model="sort" aria-label="排序" class="ref-field"><option value="rank">收藏顺序</option><option value="author">按作者</option><option value="title">按书名 / 别名</option><option value="tag">按标签</option><option value="id">按编号</option></select>
 </div>
 <div class="ref-chips"><button v-for="(name,k) in {all:'全部',dupes:'重复',unique:'独有',pending:'待确认',hidden:'隐藏'}" :key="k" :class="{active:scope===k}" @click="scope=k">{{name}}</button></div>
 <div class="summary81"><span>{{rows.length}} 部 · {{page}} / {{pages}} 页</span><button @click="reset">重置筛选</button></div>
 <article v-for="r in visible" :key="r.id">
  <button class="entry81" @click="emit('navigate','detail',{comicId:r.id,title:r.b.title})">
   <span class="cover81"><PhBookOpen :size="23"/><img v-if="images" loading="lazy" :src="coverThumbUrl(r.id)" @error="($event.target as HTMLImageElement).hidden=true" alt=""/></span>
   <span class="meta81">
    <b>{{r.note?.alias||r.b.title}}</b>
    <small v-if="r.note?.alias">{{r.b.title}}</small>
    <small>JM{{r.id}} · {{r.b.author}}</small>
    <span class="owners81" :class="{multi:r.confirmed.length>1,current:r.confirmed.length===1 && r.confirmed[0]===String(store.userProfile?.uid),pending:!r.confirmed.length}">{{r.sources.map(k=>(archive?.accounts[k].username||k)+(r.confirmed.includes(k)?'':'（待确认）')).join(' / ')}}</span>
    <small v-if="r.tags.length" class="labels81">{{r.tags.join(' · ')}}</small>
    <small v-if="r.note?.description">{{r.note.description}}</small>
   </span>
  </button>
  <button class="edit81" :aria-label="'编辑 JM'+r.id" @click="editing=r.id"><PhNotePencil :size="21"/>编辑</button>
 </article>
 <div v-if="!rows.length" class="ref-empty">没有符合条件的作品</div>
 <MobilePager v-if="pages>1" :page="page" :page-count="pages" @update:page="turn"/>
 </template>
 <ArchiveEditor :id="editing" :account="account" @close="editing=undefined"/>
</div>
</template>
<style scoped>
.archive81 .ref-title{margin-top:10px;flex-wrap:wrap}
.covers81{display:flex;align-items:center;gap:6px;min-height:42px;font-size:14px;white-space:nowrap}
.covers81 input{margin:0;width:19px;height:19px;accent-color:var(--ui-accent, #e95e24)}
.ref-title small{font-size:13px;color:var(--m-muted, #757b85)}
.archive81 input[type=search]{border:0;background:var(--m-panel, #f3f5f8);padding:12px 14px;border-radius:13px}
.archive81 .ref-chips button{flex:1 0 auto;padding:9px 6px}
.archive81 .filter81{display:flex;gap:6px;align-items:center;white-space:nowrap;font-size:13px;margin-bottom:14px;padding:10px;color:var(--m-accent, #ab471e)}
.summary81,.archive81 article{display:flex;align-items:center;justify-content:space-between}
.summary81{font-size:12px;color:var(--m-muted, #757b85)}.summary81 button{padding:6px}
.archive81 article{padding:13px 0;border-bottom:1px solid var(--m-line, #edf0f4);gap:6px}
.entry81{display:flex;flex:1;align-items:center;text-align:left;gap:12px;min-width:0}
.cover81{display:grid;place-items:center;position:relative;flex:none;width:68px;height:98px;overflow:hidden;border-radius:10px;background:var(--m-tint, #f2eee8);color:var(--m-accent, #b89575)}
.cover81 img{position:absolute;inset:0;width:100%;height:100%;object-fit:cover}
.meta81{min-width:0;flex:1}.meta81 b,.meta81 small,.owners81{display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.meta81 b{font-size:15px}.meta81 small,.owners81{font-size:12px;color:var(--m-muted, #707784);margin-top:2px}
.owners81{color:var(--ui-other, #326bac)}.owners81.current{color:var(--ui-owner,#a84b06)}.owners81.pending{color:var(--ui-warning,#904400)}.owners81.multi{color:var(--ui-multi, #8355c4)}.meta81 .labels81{color:var(--m-accent, #c65321)}
.archive81 .edit81{display:grid;justify-items:center;gap:3px;padding:12px 7px;color:var(--m-accent, #a8471b);font-size:12px}
.intro81{background:var(--m-panel, #f7f8fa);padding:20px;line-height:1.8;border-radius:16px}.intro81 p{font-size:14px;color:var(--m-muted, #626975)}
</style>
