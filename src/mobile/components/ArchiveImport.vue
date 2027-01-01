<script setup lang="ts">
import {computed,ref} from 'vue'
import {useMessage} from 'naive-ui'
import {PhDownloadSimple} from '@phosphor-icons/vue'
import {pick,preview,confirm,cancel,busy} from '../library'
import MobileSheet from './MobileSheet.vue'
const emit=defineEmits<{imported:[]}>()
const message=useMessage()
const visible=computed(()=>!!preview.value)
const warning=ref(false)
async function choose(replace=false){
 warning.value=false
 try{await pick(replace)}catch(e){message.error('导入失败 · '+String(e))}}
async function commit(){
 if(!preview.value||busy.value)return
 try{
  const replace=preview.value.replace
  await confirm()
  message.success(replace?'已重新建立本机收藏总览':'已合并到手机收藏总览')
  emit('imported')
 }catch(e){message.error('未能导入 · '+String(e))}
}
</script>
<template>
<button class="import81" :disabled="busy" @click="choose()"><PhDownloadSimple :size="17"/>导入桌面档案</button>
<button class="danger" :disabled="busy" @click="warning=true">清空本地档案并重新导入</button>
<MobileSheet v-model:showing="warning" title="清空本地档案并重新导入">
 <div class="review81">
 <p class="alert">将替换手机全部账号的收藏总览、来源、标签、别名、简介及隐藏记录。手机独有的编辑将丢失，无法撤销。</p>
 <p>仅建议在手机和桌面档案同步完全出错时使用。平时请用普通合并导入。</p>
 <p>不会修改服务器收藏、电脑文件、登录会话、下载、画廊、临时收藏或其他本机资源。</p>
 <div class="buttons"><button @click="warning=false">取消</button><button @click="choose(true)">继续选择档案</button></div>
 </div>
</MobileSheet>
<MobileSheet :showing="visible" :title="preview?.replace?'确认替换全部本地档案':'核对导入内容'" @update:showing="v=>{if(!v)cancel()}">
 <div v-if="preview" class="review81">
 <b>{{preview.accounts}} 个账号 · {{preview.books}} 部作品</b>
 <p v-if="preview.replace" class="alert">含 {{preview.hidden}} 部隐藏作品，{{preview.limited}} 个账号受显示上限影响。仅保留所选档案中的记录，全部旧来源与本机编辑将被清除，无法撤销。</p>
 <template v-else>
 <div class="numbers"><span>新增<strong>{{preview.added}}</strong></span><span>已有<strong>{{preview.overlap}}</strong></span><span>移除<strong>{{preview.removed}}</strong></span></div>
 <p>合并后共 {{preview.total}} 部，档案含 {{preview.hidden}} 部隐藏作品。按账号和 JM 编号合并，保留本机编辑的标签、别名及简介。</p>
 <p v-if="preview.limited">{{preview.limited}} 个账号受显示上限影响，未返回的旧记录保留为待确认。</p>
 <p v-if="preview.removed" class="alert">较新的完整快照或取消收藏记录会移除旧来源。失去全部来源时，该作品的本机备注也会删除。</p>
 </template>
 <p>仅更新本机数据，不会登录其他账号，也不会改动服务器收藏。</p>
 <div class="buttons"><button :disabled="busy" @click="cancel">取消</button><button :disabled="busy" @click="commit">{{busy?'保存中…':preview.replace?'确认清空并重新导入':'确认合并'}}</button></div>
 </div>
</MobileSheet>
</template>
<style scoped>
.danger{color:var(--ui-danger, #bf4030);background:none;border:0;padding:10px 4px;font-size:13px}

button.import81{display:inline-flex;align-items:center;gap:5px;background:var(--ui-tint, var(--m-panel, #ffefe5));color:var(--m-accent, #bb4710);border:none;padding:9px 12px;border-radius:12px;font-size:13px;font-weight:600}
.numbers,.buttons{display:flex;gap:10px;margin-top:17px}.numbers span,.buttons button{background:var(--m-panel, #f4f5f8);padding:12px 6px;text-align:center;border-radius:12px;flex:1;border:none}.numbers strong{display:block;font-size:22px}.review81 p{color:var(--m-muted, #616979);line-height:1.75}.review81 .alert{color:var(--ui-warning, #b14c14)}.buttons button:last-child{background:var(--ui-primary, #e86028);color:var(--ui-on-primary, #fff)}
</style>