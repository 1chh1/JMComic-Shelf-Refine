<script setup lang="ts">
import { computed, ref } from 'vue'
import { useMessage } from 'naive-ui'
import { PhUsers } from '@phosphor-icons/vue'
import { accounts,listAccounts,setFavorite,warning,writing } from '../accounts'
import { archive,owner,refreshLibrary,fault,busy } from '../library'
import { useStore } from '../../store'
import MobileSheet from './MobileSheet.vue'

const props=defineProps<{id:number;favorite:boolean}>()
const emit=defineEmits<{changed:[]}>()
const store=useStore(), msg=useMessage()
const showing=ref(false), loading=ref(false), selected=ref(''), error=ref('')
const target=computed(()=>accounts.value.find(a=>a.uid===selected.value))
const sources=computed(()=>archive.value?.comics[props.id]?.sources??{})
const owners=computed(()=>{
 const ids=Object.keys(sources.value).filter(uid=>sources.value[uid]?.favorite?.confirmed)
 const current=store.userProfile?.uid
 if(current&&props.favorite&&!ids.includes(current))ids.push(current)
 return ids
})
const pending=computed(()=>Object.keys(sources.value).filter(uid=>sources.value[uid]?.favorite?.confirmed===false))
const duplicate=computed(()=>owners.value.some(uid=>uid!==selected.value))
async function open(){
 showing.value=true
 selected.value=''
 error.value=''
 loading.value=true
 try{
  await Promise.all([listAccounts(),refreshLibrary()])
  if(fault.value||busy.value||!archive.value)throw Error('无法核对本机总览，请稍后再试')
 }catch(e){error.value=String(e)}
 finally{loading.value=false}
}
async function refresh(uid:string){
 loading.value=true
 try{await listAccounts(uid)}catch(e){msg.error(String(e))}finally{loading.value=false}
}
async function submit(){
 const uid=selected.value,id=props.id
 if(!target.value||!uid||writing.value||loading.value||!showing.value)return
 try{
  const r=await setFavorite(uid,id,true,true)
  if(store.userProfile?.uid===uid&&props.id===id)emit('changed')
  if(warning(r))msg.warning(warning(r),{duration:6000})
  else msg.success(r.changed?'已收藏并更新总览':'目标账号已收藏，已核对总览')
  showing.value=false
 }catch(e){msg.error(String(e),{duration:6000});selected.value=''}
}
</script>
<template>
<button class="cross-entry" type="button" :disabled="writing" @click="open"><PhUsers :size="18"/>跨账号收藏</button>
<MobileSheet v-model:showing="showing" :title="'跨账号收藏 · JM'+id">
 <div class="cross-body">
  <p v-if="error">{{error}}</p>
  <p v-else-if="loading">正在核对…</p>
  <p v-else-if="!accounts.length">请先到「我的」添加登录账号。档案来源不能直接登录。</p>
  <template v-else>
   <p>已收藏记录 · {{owners.map(owner).join('、')||'本机未记录'}}</p>
   <p v-if="pending.length">待确认 · {{pending.map(owner).join('、')}}</p>
   <div v-for="a in accounts" :key="a.uid" class="cross-row">
    <button :class="{chosen:selected===a.uid}" :disabled="writing||a.expired" @click="selected=a.uid">
     <b>{{a.name}} {{store.userProfile?.uid===a.uid?'· 当前':''}}</b>
     <small>UID {{a.uid}} · {{a.count??'未知'}} 部 {{a.expired?'· 需重新登录':owners.includes(a.uid)?'· 已有记录':''}}</small>
    </button>
    <button :disabled="writing" @click="refresh(a.uid)">刷新数量</button>
   </div>
   <template v-if="target">
    <p v-if="duplicate" class="warn">其他账号已有收藏记录。继续可能造成重复收藏。</p>
    <p>目标为 {{target.name}}（UID {{target.uid}}）。已收藏时只核对，不会取消或切换账号。</p>
    <button class="confirm" :disabled="writing" @click="submit">{{writing?'核对中…':duplicate?'确认仍要收藏':'确认收藏'}}</button>
   </template>
  </template>
 </div>
</MobileSheet>
</template>
<style scoped>
.cross-entry,.cross-body button{border:none;border-radius:12px;padding:12px;background:var(--ui-tint, #ed762d12);color:var(--m-accent, #b04b12);font-size:14px}
.cross-entry{display:flex;width:100%;align-items:center;justify-content:center;gap:7px;margin:10px 0}
.cross-body{color:var(--m-ink, #37312e);font-size:14px;line-height:1.6;overflow-wrap:anywhere}
.cross-row{display:flex;align-items:center;gap:6px;margin:8px 0}
.cross-row button:first-child{flex:1;min-width:0;text-align:left;color:inherit}
.cross-body small{display:block;color:var(--m-muted, #766e69)}
.cross-row .chosen{box-shadow:inset 0 0 0 2px var(--ui-accent, #db6b25)}
.cross-body .confirm{width:100%;background:var(--ui-primary, #c55417);color:var(--ui-on-primary, white);font-weight:bold}
.cross-body .warn{color:var(--ui-warning, #b43a19);font-weight:bold}
.cross-body button:disabled{opacity:.55}
</style>
