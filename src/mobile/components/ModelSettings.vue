<script setup lang="ts">
import {computed,ref,watch,onBeforeUnmount} from 'vue'
import {clean,presets,settings,save} from '../../ai/config'
import {credential,transport} from '../../ai/transport'
import {embedding,preferences,validate,vectorKey,saveVectors} from '../../ai/vectors'
import {modelOperations,keysReset,indexCall,inspect,message} from '../models'
import {revision} from '../library'
const vector=ref(false),open=ref(false),key=ref(''),status=ref(''),busy=ref(false)
const draft=ref({...preferences.value})
const config=ref(clean(settings.value))
const profile=computed(()=>config.value.profiles[config.value.provider]!)
const endpoint=computed(()=>vector.value?draft.value:profile.value)
const pending=ref<Awaited<ReturnType<typeof inspect>>>()
let cancel:(()=>void)|undefined
let generation=0
function checkKey(){
  const id=++generation
  key.value=status.value=''
  if(open.value&&!busy.value&&endpoint.value.base.startsWith('https://'))void (vector.value?vectorKey:credential)(endpoint.value.base).then(ok=>{
    if(id===generation)status.value=ok?'已保存密钥':'未配置密钥'
  }).catch(e=>{if(id===generation)status.value=message(e)})
}
watch([open,vector,settings,preferences,keysReset],()=>{
  draft.value={...preferences.value}
  config.value=clean(settings.value)
  checkKey()
},{flush:'sync'})
watch([()=>config.value.provider,()=>endpoint.value.base],checkKey,{flush:'sync'})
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
    const opts=isVector?validate(draft.value):undefined
    const chat=clean(config.value)
    if(!isVector&&op!=='clear'&&(['limit','maxTokens','timeout'] as const).some(k=>chat[k]!==config.value[k])){
      status.value='请按高级设置中的范围填写整数'
      return
    }
    const {base,model}=opts??chat.profiles[chat.provider]!
    if(!base)throw Error('address')
    if(op!=='clear'&&!model)throw Error('modelError')
    const access=isVector?vectorKey:credential
    if(op==='clear'){
      await access(base,'')
      status.value='此地址的密钥已清除'
      return
    }
    if(op==='test'){
      if(key.value) {status.value='请先保存新密钥';return}
      const runner=opts?embedding(opts):transport(chat)
      cancel=runner.cancel
      if('embed' in runner)await runner.embed(['连接测试'])
      else await runner.ask('仅返回 JSON 对象 {"ok":true}，不要解释。','连接测试')
      status.value='连接成功'
      return
    }
    const has=await access(base,key.value.trim()||undefined)
    if(opts)saveVectors(opts)
    else save(chat)
    status.value=has?'配置与密钥已保存':'配置已保存，未配置密钥'
  }catch(e){status.value=message(e)}
  finally{modelOperations.value--;busy.value=false;key.value='';cancel=undefined}
}
</script>
<template>
<div class="models">
<button class="model-link" :disabled="busy||!!pending" @click="open=!open">{{open?'收起配置':'模型与向量索引　›'}}</button>
<div v-if="open">
<p>密钥由 Android Keystore 加密，设备共享，按地址和用途隔离。</p>
<fieldset :disabled="busy||!!pending">
<select v-model="vector" aria-label="模型用途"><option :value="false">云端聊天</option><option :value="true">Embedding 向量</option></select>
<template v-if="vector">
<label>服务地址<input v-model.trim="draft.base" type="url"/></label>
<label>模型名<input v-model.trim="draft.model"/></label>
<label>维度<input v-model.number="draft.dim" type="number" min="64" max="4096"/></label>
<label><input type="checkbox" v-model="draft.sendDim"/> 请求指定维度</label></template>
<template v-else>
<label>服务商<select v-model="config.provider">
<option v-for="([name],i) in presets" :value="i" :key="name">{{name==='Custom'?'自定义兼容接口':name}}</option>
</select></label>
<label>服务地址<input v-model.trim="profile.base" type="url" :readonly="!!presets[config.provider][1]" placeholder="https://…"/></label>
<label>模型名<input v-model.trim="profile.model" maxlength="256"/></label>
<details class="limits">
<summary>高级设置 · 每路最多 {{config.limit}} 本候选</summary>
<label>每路候选数（5–60）<input v-model.number="config.limit" type="number" min="5" max="60" inputmode="numeric"/></label>
<label>单次输出 Token（128–8192）<input v-model.number="config.maxTokens" type="number" min="128" max="8192" inputmode="numeric"/></label>
<label>单次超时秒数（10–180）<input v-model.number="config.timeout" type="number" min="10" max="180" inputmode="numeric"/></label>
<small>增加候选数或输出上限可能提高费用。每次最多展示 20 本。</small>
</details>
<p>云端 AI 会发送提问、追问上下文和候选公开资料。可选附带以下本地字段</p>
<div class="privacy">
<label><input type="checkbox" v-model="config.alias"/>别名</label>
<label><input type="checkbox" v-model="config.tags"/>自定义标签</label>
<label><input type="checkbox" v-model="config.notes"/>个人备注</label>
</div>
</template>
<label>API Key<input v-model="key" type="password" autocomplete="new-password" placeholder="留空沿用此地址的密钥"/></label>
<p>测试仅发送「连接测试」，可能计费。</p>
<button @click="action('save')">保存</button><button @click="action('test')">测试连接</button><button @click="action('clear')">清除密钥</button>
<template v-if="vector"><p>先导入收藏总览并保存匹配的向量配置。RVI1 ≤ 64 MiB，按编号及内容摘要关联。</p>
<button @click="action('pick')">导入桌面索引</button><button @click="action('inspect')">检查索引</button></template>
</fieldset>
<p role="status">{{status}}</p>
<div v-if="pending"><button :disabled="busy" @click="action('confirm')">确认替换索引</button><button :disabled="busy" @click="discard();status='已取消'">取消</button></div>
</div></div>
</template>
<style scoped>
.models{font-size:13px;line-height:1.5;overflow-wrap:anywhere}
.models fieldset{border:0;padding:0;margin:0;min-width:0}
.models input:not([type=checkbox]),.models select{display:block;width:100%;border:1px solid var(--m-line, #dedde3);border-radius:10px;background:var(--m-page, white);color:inherit;padding:9px;margin:5px 0}
.models button{padding:8px 10px;background:var(--ui-tint, var(--m-panel, #fff0e8));color:var(--m-accent, #a63c10);border-radius:9px;margin:3px}
.limits{margin:8px 0}.limits summary{padding:7px 0;color:var(--m-accent, #a2390d)}
.privacy{display:flex;flex-wrap:wrap;gap:10px}
.models .model-link{background:none;padding:7px 0;margin:0;font-weight:600}
</style>
