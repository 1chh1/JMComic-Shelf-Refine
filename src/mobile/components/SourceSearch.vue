<script setup lang="ts">
import { ref,watch } from 'vue'
import { useMessage } from 'naive-ui'
import { sourceTitle } from '../../search/sourceTitle'
import MobileSheet from './MobileSheet.vue'
const emit=defineEmits<{search:[text:string]}>()
const showing=ref(false),raw=ref(''),text=ref('')
const msg=useMessage()
function open(){
 const bridge=(window as unknown as {JMGallery?:{openSourceSearch?:()=>boolean}}).JMGallery
 try{if(bridge?.openSourceSearch?.())return}catch{/* no browser */}
 msg.warning('无法启动浏览器，请手动打开 https://soutubot.moe/')
}
function clean(){
 try{text.value=sourceTitle(raw.value).title||raw.value}
 catch{text.value=raw.value}
}
watch(raw,clean)
function submit(){
 if(!text.value.trim())return
 showing.value=false
 emit('search',text.value.trim())
}
</script>
<template>
<button class="source-open" type="button" @click="showing=true">以图搜源</button>
<MobileSheet v-model:showing="showing" title="以图搜源">
 <div class="source-body">
  <p>图片由第三方网站处理。请自行选择上传，复制作品标题后返回这里。</p>
  <button type="button" @click="open">打开搜图站 · soutubot.moe ↗</button>
  <label>原标题<textarea v-model="raw" rows="3" maxlength="2000" placeholder="长按粘贴标题，自动清洗" /></label>
  <label>搜索词<input v-model="text" placeholder="可手动修改" @keydown.enter.prevent="submit"/></label>
  <div><button type="button" @click="clean">重新清洗</button>
  <button type="button" @click="text=raw">恢复原文</button>
  <button type="button" class="go" :disabled="!text.trim()" @click="submit">回填并搜索</button></div>
 </div>
</MobileSheet>
</template>
<style scoped>
.source-open,.source-body button{border:0;border-radius:10px;padding:9px;background:var(--ui-tint, #ed762d18);color:var(--m-accent, #b65017);font-size:13px;white-space:nowrap}
.source-body{color:var(--m-ink, #393332);font-size:14px;line-height:1.6}
.source-body label{display:block;margin:14px 0}
.source-body textarea,.source-body input{display:block;width:100%;box-sizing:border-box;padding:12px;margin-top:4px;border:1px solid var(--m-line, #ded8d5);border-radius:10px;font:inherit}
.source-body div{display:flex;gap:6px;flex-wrap:wrap}
.source-body .go{background:var(--ui-primary, #c55417);color:var(--ui-on-primary, white);margin-left:auto}
.source-body .go:disabled{opacity:.5}
</style>
