<script setup lang="ts">
import {ref,watch,onBeforeUnmount} from 'vue'
import {credential,transport} from '../../ai/transport'
import {embedding,preferences,validate,vectorKey,saveVectors} from '../../ai/vectors'
import {modelOperations,keysReset,chat,chatConfig,indexCall,inspect,message} from '../models'
import {revision} from '../library'
const vector=ref(false),open=ref(false),key=ref(''),status=ref(''),busy=ref(false)
const draft=ref({...preferences.value,...chat.value})
const pending=ref<Awaited<ReturnType<typeof inspect>>>()
let cancel:(()=>void)|undefined
let generation=0
function reset(){
  key.value=''
  draft.value={...preferences.value,...(vector.value?{}:chat.value)}
  status.value=''
  const id=++generation
  if(open.value&&!busy.value)void (vector.value?vectorKey:credential)(draft.value.base).then(ok=>{
    if(id===generation)status.value=ok?'已保存密钥':'未配置密钥'
  }).catch(e=>{if(id===generation)status.value=message(e)})
}
watch([open,vector,chat,preferences,keysReset],reset,{flush:'sync'})
async function discard(){
  const item=pending.value
  pending.value=undefined
  if(item)await indexCall('cancel',item.spec,{session:item.token}).catch(()=>{})
}
onBeforeUnmount(()=>{generation++;cancel?.();void discard()})
async function action(op:string){
  if(busy.value||modelOperations.value)return
  modelOperations.value++
  busy.value=true
  const id=++generation
  status.value='处理中…'
  try{
    if(op==='pick'||op==='inspect'){
      const item=await inspect(op)
      if(op==='pick')pending.value=item
      if(id!==generation){await discard();return}
      status.value=item?item.spec.model+' · '+item.spec.dim+' 维 · 匹配 '+item.keys.length+' / '+item.total+' 条':'已取消'
      return
    }
    if(op==='confirm'){
      const item=pending.value!
      if(item.version!==revision.value)throw Error('stale')
      await indexCall('confirm',item.spec,{keys:item.keys,session:item.token})
      pending.value=undefined
      status.value='已导入，原收藏与备注不变'
      return
    }
    const isVector=vector.value
    const opts=validate({...draft.value,base:draft.value.base.trim().replace(/\/chat\/completions\/?$/,'')})
    const {base,model}=opts
    const access=isVector?vectorKey:credential
    if(op==='clear'){
      await access(base,'')
      status.value='此地址的密钥已清除'
      return
    }
    if(op==='test'){
      if(key.value) {status.value='请先保存新密钥';return}
      const runner=isVector?embedding(opts):transport(chatConfig({base,model}))
      cancel=runner.cancel
      if('embed' in runner)await runner.embed(['连接测试'])
      else await runner.ask('仅回复 OK','连接测试')
      status.value='连接成功'
      return
    }
    const has=await access(base,key.value.trim()||undefined)
    if(isVector)saveVectors(opts)
    else {
      localStorage.setItem('mobile.chat',JSON.stringify({base,model}))
      chat.value={base,model}
    }
    status.value=has?'配置与密钥已保存':'配置已保存，未配置密钥'
  }catch(e){status.value=message(e)}
  finally{modelOperations.value--;busy.value=false;key.value='';cancel=undefined}
}
</script>
<template>
<div class="models">
<button class="model-link" :disabled="busy||!!pending" @click="open=!open">{{open?'收起配置':'模型与向量索引　›'}}</button>
<div v-if="open">
<p>OpenAI 兼容服务 · 设备共享。密钥由 Android Keystore 加密，按地址和用途分开。换地址前可清除旧密钥。</p>
<fieldset :disabled="busy||!!pending">
<select v-model="vector" aria-label="模型用途"><option :value="false">云端聊天</option><option :value="true">Embedding 向量</option></select>
<label>服务地址<input v-model.trim="draft.base" type="url" @input="generation++;key='';status=''"/></label>
<label>模型名<input v-model.trim="draft.model"/></label>
<template v-if="vector"><label>维度<input v-model.number="draft.dim" type="number" min="64" max="4096"/></label>
<label><input type="checkbox" v-model="draft.sendDim"/> 请求指定维度</label></template>
<label>API Key<input v-model="key" type="password" autocomplete="new-password" placeholder="留空沿用此地址的密钥"/></label>
<p>测试仅发送「连接测试」，可能计费。</p>
<button @click="action('save')">保存</button><button @click="action('test')">测试连接</button><button @click="action('clear')">清除密钥</button>
<p>先导入收藏总览并保存匹配的向量配置。RVI1 ≤ 64 MiB，按编号及内容摘要关联。</p>
<button @click="action('pick')">导入桌面索引</button><button @click="action('inspect')">检查索引</button>
</fieldset>
<p role="status">{{status}}</p>
<div v-if="pending"><button :disabled="busy" @click="action('confirm')">确认替换索引</button><button :disabled="busy" @click="discard();status='已取消'">取消</button></div>
</div></div>
</template>
<style scoped>
.models{font-size:13px;line-height:1.5;overflow-wrap:anywhere}
.models fieldset{border:0;padding:0;margin:0;min-width:0}
.models input:not([type=checkbox]),.models select{display:block;width:100%;border:1px solid #dedde3;border-radius:10px;background:white;color:inherit;padding:9px;margin:5px 0}
.models button{padding:8px 10px;background:#fff0e8;color:#a63c10;border-radius:9px;margin:3px}
.models .model-link{background:none;padding:7px 0;margin:0;font-weight:600}
</style>
