<script setup lang="ts">
import AppearanceSettings from '../../shared/AppearanceSettings.vue'
import AboutSoftware from '../components/AboutSoftware.vue'
import AuthorTransfer from '../../shared/AuthorTransfer.vue'
import {t} from '../../i18n'
import {hideHanman} from '../rankingFilter'
import {night} from '../theme'
import {temporaryActive,followingActive} from '../library'
import MobileSheet from '../components/MobileSheet.vue'
import {recover,type Recovery,writing} from '../accounts'
import {modelOperations} from '../models'
import ModelSettings from '../components/ModelSettings.vue'
import {overviewActive} from '../library'
import {useDialog,useMessage} from 'naive-ui'
import {computed,onMounted,ref} from 'vue'
import {PhArrowClockwise} from '@phosphor-icons/vue'
import {accounts,changeAccount,listAccounts,switching,expired,authAttempt} from '../accounts'
import {useStore} from '../../store'

import {historySource,setHistorySource} from '../../historySource'
import {longPressSave,setLongPressSave} from '../useLongPressSave'
import {readerVolumeKeys,setReaderVolumeKeys} from '../useReaderVolume'
const emit=defineEmits<{login:[];navigate:[screen:'favorite']}>()
const store=useStore(),dialog=useDialog(),msg=useMessage()
const loading=ref(false)
const lastAccount=computed(()=>accounts.value.find(a=>a.current))
const refreshUid=computed(()=>store.userProfile?.uid || lastAccount.value?.uid)
async function refreshLogin(){
 const uid=refreshUid.value
 if(!uid || switching.value || writing.value || loading.value)return
 try{
  await changeAccount({kind:'restore',uid})
  msg.success('登录状态已刷新')
 }catch(e){msg.warning(String(e))}
}
async function refresh(uid?:string){
 if(loading.value)return
 loading.value=true
 try{await listAccounts(uid)}catch(e){msg.error(String(e))}finally{loading.value=false}
}
onMounted(()=>void refresh())
async function select(uid:string){
 try{await changeAccount({kind:'switch',uid});msg.success('已切换账号')}
 catch(e){msg.error(String(e))}
}
function forget(uid:string){
 const current=uid===store.userProfile?.uid
 dialog.warning({title:current?'退出当前账号？':'移除本机账号？',content:'仅删除 UID '+uid+' 的本机登录会话。不会删除在线收藏、总览、标签或备注。',positiveText:current?'退出登录':'移除',negativeText:'取消',async onPositiveClick(){
  try{await changeAccount({kind:'forget',uid})}catch(e){msg.error(String(e))}
 }})
}
const recovery=ref<Recovery>()
const finalStep=ref(false),resetting=ref(false)
const titles={resetSessions:'重置本机登录会话',resetModels:'重置本机 AI 密钥'}
function closeRecovery(){
 if(!resetting.value){recovery.value=undefined;finalStep.value=false}
}
async function execute(){
 if(!recovery.value||resetting.value||!finalStep.value)return
 resetting.value=true
 const kind=recovery.value
 try{
  await recover(kind)
  msg.success(kind==='resetSessions'?'已退出全部账号，请重新登录':'已清除全部 API Key，请重新填写')
 }catch(e){msg.error(String(e))}
 finally{resetting.value=false;closeRecovery()}
}
</script>
<template><section class="ref-page">
<div class="profile-box">
<div class="profile-name"><b>{{store.userProfile?.username||'尚未登录'}}</b>
<button v-if="refreshUid" class="refresh-login" aria-label="刷新登录状态" :disabled="loading||switching||writing" @click="refreshLogin"><PhArrowClockwise :size="22"/></button></div>
<p v-if="authAttempt" role="status">正在核实登录状态…（{{authAttempt}}/3）</p>
<p v-else-if="!store.userProfile && lastAccount">上次登录：{{lastAccount.name}}{{lastAccount.expired?' · 需重新登录':''}}</p>
<p v-else>{{store.userProfile?(expired?'登录待核实，请刷新或重新添加':store.userProfile.album_favorites<0?'收藏数量未知':'收藏 '+store.userProfile.album_favorites+' 部'):'登录后查看在线收藏和历史'}}</p>
<button v-if="store.userProfile" class="ref-primary" :disabled="switching||writing" @click="forget(store.userProfile.uid)">退出登录</button>
<button v-else class="ref-primary" :disabled="switching" @click="emit('login')">登录账号</button></div>
<div class="ref-title"><h2>本机账号</h2><button class="account-link" @click="emit('login')">＋ 添加账号</button></div>
<p v-if="!accounts.length" class="account-empty">登录后可在这里切换账号。导入的档案不会自动登录。</p>
<div v-for="a in accounts" :key="a.uid" class="account-row">
 <div><b>{{a.name}} {{store.userProfile?.uid===a.uid?' · 当前':''}}</b><small>UID {{a.uid}} · {{a.count??'未知'}} 部 {{a.expired?' · 需重新登录':''}}</small></div>
 <button class="account-link" :disabled="loading" @click="refresh(a.uid)">刷新数量</button>
 <template v-if="store.userProfile?.uid!==a.uid">
  <button class="account-link" :disabled="switching||loading||a.expired" @click="select(a.uid)">切换</button>
  <button class="account-link danger" @click="forget(a.uid)">移除</button>
 </template>
</div>
<button class="ref-field" style="text-align:left;font-weight:600" @click="followingActive=false;temporaryActive=false;overviewActive=true;emit('navigate','favorite')">收藏总览 · 导入桌面档案　›</button>
<AuthorTransfer/>
<div class="ref-title"><h2>设置</h2></div>
<label class="ref-option">{{t('ranking.hideHanman')}}<input v-model="hideHanman" type="checkbox" role="switch" /></label>
<!-- 配色卡已接管选择，保留旧明暗绑定以兼容已有偏好。 -->
<label v-show="false" class="ref-option">{{t('appearance.quick')}}<input v-model="night" type="checkbox" role="switch" /></label>
<AppearanceSettings mobile/>
<ModelSettings/>
<div class="ref-title"><h2>阅读偏好</h2></div>
<div class="ref-option">历史来源<select :value="historySource" @change="setHistorySource(($event.target as HTMLSelectElement).value==='local'?'local':'official')"><option value="local">本机记录</option><option value="official">账号历史</option></select></div>
<label class="ref-option">音量键翻页<input type="checkbox" :checked="readerVolumeKeys" @change="setReaderVolumeKeys(($event.target as HTMLInputElement).checked)"/></label>
<label class="ref-option">长按保存原图<input type="checkbox" :checked="longPressSave" @change="setLongPressSave(($event.target as HTMLInputElement).checked)"/></label>
<div class="ref-title"><h2>安全与恢复</h2></div>
<button v-for="(title,kind) in titles" :key="kind" class="ref-option danger recovery"
 :disabled="loading||switching||writing||!!modelOperations" @click="recovery=kind">{{title}}</button>
<MobileSheet :showing="!!recovery" :title="recovery?titles[recovery]:''" @update:showing="closeRecovery">
 <p v-if="recovery==='resetSessions'">清除全部本机账号的加密会话与密钥，需逐个重新登录。待核对的收藏操作记录也会丢失，请先核实服务器状态，系统不会重发。不会清除 AI 密钥。</p>
 <p v-else>清除所有地址的聊天与 Embedding API Key 和对应加密密钥，需重新填写。保留登录会话、地址、模型、维度、向量索引及最近提问。</p>
 <p>不会修改服务器收藏、本地总览、标签、备注、下载、阅读历史、画廊、临时收藏或其他设置。</p>
 <b v-if="finalStep" class="danger">此操作无法撤销，确定继续吗？</b>
 <button class="ref-field" :disabled="resetting" @click="closeRecovery">取消</button>
 <button v-if="!finalStep" class="ref-field danger" @click="finalStep=true">继续重置</button>
 <button v-else-if="recovery" class="ref-primary" :disabled="resetting" @click="execute">确认{{titles[recovery]}}</button>
</MobileSheet>
<AboutSoftware/>
</section></template>
<style scoped>
.profile-name{display:flex;align-items:center;gap:4px}
.profile-name b{min-width:0}
.profile-name .refresh-login{display:grid;place-items:center;flex:none;width:44px;height:44px;color:var(--m-accent,#cd5a15)}
.account-row{display:flex;gap:4px;align-items:center;padding:10px 0;border-bottom:1px solid #8882}
.account-row div{flex:1;min-width:0;overflow-wrap:anywhere}
.account-row small,.account-empty{display:block;font-size:12px;opacity:.72;margin:5px 0 10px}
.account-link{font-size:13px;color:var(--m-accent, #cd5a15);padding:10px 4px;background:none;border:0}
.recovery{width:100%;background:none;border:0;text-align:left}
.danger{color:var(--ui-danger, #bd3740)}
</style>
