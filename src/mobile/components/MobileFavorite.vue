<script setup lang="ts">
import { ref,watch } from 'vue'
import { PhStar } from '@phosphor-icons/vue'
import { useMessage,useDialog } from 'naive-ui'
import { setFavorite,warning,writing } from '../accounts'
import { useStore } from '../../store'
const props=defineProps<{comicId:number;isFavorite:boolean}>()
const emit=defineEmits<{favoriteChanged:[]}>()
const store=useStore(), msg=useMessage(), dialog=useDialog()
const active=ref(false),busy=ref(false)
watch(()=>[props.comicId,props.isFavorite,store.userProfile?.uid],()=>active.value=props.isFavorite,{immediate:true})
function toggle(){
 const uid=store.userProfile?.uid, id=props.comicId, desired=!active.value
 if(!uid)return msg.info('请先登录')
 async function apply(){
   if(!uid||busy.value||uid!==store.userProfile?.uid||props.comicId!==id)return
   busy.value=true
   try{
    const r=await setFavorite(uid,id,desired)
    if(store.userProfile?.uid!==uid||id!==props.comicId)return
    active.value=r.favorite
    if(warning(r))msg.warning(warning(r))
    else msg.success(desired?'已收藏':'已取消收藏')
    emit('favoriteChanged')
   }catch(e){msg.error(String(e));emit('favoriteChanged')}finally{busy.value=false}
 }
 if(desired) void apply()
 else dialog.warning({title:'取消收藏？',content:'将从当前账号的在线收藏中移除。',positiveText:'确认移除',negativeText:'返回',onPositiveClick:apply})
}
</script>
<template><button type="button" :disabled="busy||writing" :aria-label="active?'取消收藏':'收藏'" style="display:grid;place-items:center;color:inherit;border:0;background:none;padding:0 9px" @click="toggle"><PhStar :size="23" :color="active?'#ed762d':'currentColor'" :weight="active?'fill':'regular'"/></button></template>