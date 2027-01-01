<script setup lang="ts">
import {ref,computed,watch} from 'vue'
import {t} from '../../i18n'
import {useMessage} from 'naive-ui'
import MobileSheet from './MobileSheet.vue'
import {archive,owner,revision,write,busy,normalized,uniqueTags} from '../library'
const props=defineProps<{id?:number;account:string}>()
const emit=defineEmits<{close:[]}>()
const msg=useMessage()
const active=computed(()=>props.id?archive.value?.comics[props.id]:undefined)
const sources=computed(()=>Object.entries(active.value?.sources||{}))
const owners=computed(()=>sources.value.filter(([,s])=>s.favorite?.confirmed).map(([uid])=>uid))
const uid=ref(''),alias=ref(''),description=ref(''),draft=ref(''),tags=ref<string[]>([]),base=ref('')
const choices=computed(()=>uniqueTags([...(archive.value?.accounts[uid.value]?.customTags||[]),...tags.value]))
const selected=(name:string)=>tags.value.some(s=>normalized(s)===normalized(name))
function toggle(name:string){
 tags.value=selected(name)?tags.value.filter(s=>normalized(s)!==normalized(name)):[...tags.value,name]
}
function add(){
 const name=draft.value.trim()
 if(!name)return true
 if(Array.from(name).length>40||/[\x00-\x1F\x7f]/.test(name)){msg.warning('标签最多 40 字，不能含控制字符');return false}
 if(!selected(name))toggle(choices.value.find(s=>normalized(s)===normalized(name))||name)
 draft.value=''
 return true
}
function choose(id:string){
 uid.value=id
 tags.value=[...(active.value?.sources[id]?.customTags||[])]
 draft.value=''
}
const changed=computed(()=>JSON.stringify(tags.value)!==JSON.stringify(active.value?.sources[uid.value]?.customTags||[]))
const confirming=ref(false)
const hidden=computed(()=>!!props.id && !!archive.value?.hidden?.includes(props.id))
const dirty=computed(()=>{
 const note=props.id?archive.value?.notes?.[props.id]:undefined
 return changed.value||!!draft.value.trim()||alias.value!==(note?.alias||'')||description.value!==(note?.description||'')
})
async function setHidden(value:boolean){
 if(!props.id||!active.value||busy.value||dirty.value||value===hidden.value||value&&!confirming.value)return
 try{
  await write({kind:'setHidden',revision:base.value,id:props.id,hidden:value})
  msg.success(t(value?'overview.hiddenDone':'overview.restored',{count:1}))
  emit('close')
 }catch(e){msg.error(String(e))}
}
watch(()=>props.id,id=>{
 confirming.value=false
 if(!id)return
 base.value=revision.value
 alias.value=archive.value?.notes?.[id]?.alias||''
 description.value=archive.value?.notes?.[id]?.description||''
 choose(owners.value.includes(props.account)?props.account:owners.value[0]||'')
},{immediate:true})
async function save(){
 if(!props.id||!add())return
 if(Array.from(alias.value).length>200||Array.from(description.value).length>10000){msg.warning('别名最多 200 字，简介最多 10000 字');return}
 try{
  await write({kind:'edit',revision:base.value,id:props.id,uid:uid.value||null,tags:changed.value?[...tags.value]:null,note:{alias:alias.value,description:description.value}})
  msg.success('已保存到手机总览');emit('close')
 }catch(e){msg.error(String(e))}
}
</script>
<template>
<MobileSheet :showing="!!id" :busy="busy" title="编辑本地记录" @update:showing="v=>{if(!v&&!busy)emit('close')}">
<template v-if="active">
<div class="edit81">
 <b>{{active.title}}</b><p>JM{{id}} · {{active.author}}</p>
 <template v-if="confirming">
  <p>{{t('overview.hideBookHint',{count:sources.length})}}</p>
  <div class="new81">
   <button :disabled="busy" @click="confirming=false">{{t('common.cancel')}}</button>
   <button :disabled="busy" @click="setHidden(true)">{{t('overview.confirmHide')}}</button>
  </div>
 </template>
 <template v-else>
 <label>重命名（保留原标题）<input v-model="alias" class="ref-field" placeholder="输入更好找的名字"/></label>
 <label>自定义简介<textarea v-model="description" class="ref-field" rows="4" placeholder="剧情、类型或自己的想法…"/></label>
 <p>同一部作品的别名和简介由所有来源共用。</p>
 <h3>账号标签</h3>
 <template v-if="owners.length">
  <select class="ref-field" :value="uid" :disabled="changed||!!draft.trim()" @change="choose(($event.target as HTMLSelectElement).value)">
    <option v-for="key in owners" :key="key" :value="key">{{owner(key)}}</option>
  </select>
  <p>{{changed||draft.trim()?'请先保存当前账号的修改，再切换标签归属。':'只修改所选账号。点击已有标签可选中或取消。'}}</p>
  <div class="tag81"><button v-for="item in choices" :key="item" :aria-pressed="selected(item)" @click="toggle(item)">{{item}}</button></div>
  <div class="new81"><input v-model="draft" placeholder="新增标签" @keydown.enter.prevent="!$event.isComposing&&add()"/><button @click="add">添加</button></div>
 </template>
 <p v-else>此记录没有已确认收藏的账号，只能编辑别名和简介。</p>
 <div class="source81" v-for="[key,source] in sources" :key="key"><b>{{owner(key)}}</b> · {{source.favorite?.confirmed?'已确认':source.favorite?'待确认':'仅分类'}}<br/>{{source.customTags.join(' · ')||'无自定义标签'}}</div>
 <button class="visibility81" :disabled="busy||dirty" @click="hidden?setHidden(false):confirming=true">
  {{t(hidden?'overview.restore':'overview.hideBook')}}
 </button>
 <p v-if="dirty">{{t('overview.saveFirst')}}</p>
 <button class="save81" :disabled="busy" @click="save">{{busy?'保存中…':'保存到本机'}}</button>
 </template>
</div></template>
<p v-else>该作品已移除，请关闭后刷新。</p>
</MobileSheet>
</template>
<style scoped>
.edit81{font-size:14px;overflow-wrap:anywhere}.edit81 h3{margin:16px 0 8px}.edit81 p{font-size:12px;color:var(--m-muted, #747b89);margin:6px 0 11px}
.edit81 input,.edit81 textarea,.edit81 select{padding:11px;border:0;background:var(--m-panel, #f4f5f8);border-radius:10px;width:100%;margin:6px 0;font:inherit;box-sizing:border-box}
.edit81 label{display:block;margin-top:10px;font-weight:600}.edit81 label>*{font-weight:400}
.tag81,.new81{display:flex;gap:7px;align-items:center}.tag81{flex-wrap:wrap;margin-bottom:6px}
.edit81 button{background:var(--m-panel, #f0f2f5);color:var(--m-ink, #4a5263);border:0;padding:9px 13px;border-radius:12px;max-width:100%;overflow-wrap:anywhere}
.new81 input{flex:1;min-width:0}.tag81 button[aria-pressed=true]{background:var(--ui-tint, var(--m-panel, #ffeddf));color:var(--m-accent, #c3480e)}
.source81{font-size:13px;line-height:1.7;padding:9px 0;border-top:1px solid var(--m-line, #eee)}
.edit81 .visibility81{width:100%;min-height:42px;margin:8px 0 12px}
.edit81 button:disabled{opacity:.55}
.edit81 .save81{position:sticky;bottom:0;background:var(--ui-primary, #e95e24);color:var(--ui-on-primary, white);width:100%;height:46px;font-weight:600}
</style>