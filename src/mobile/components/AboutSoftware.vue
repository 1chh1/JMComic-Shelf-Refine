<script setup lang="ts">
import {ref,onBeforeUnmount} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import MobileSheet from './MobileSheet.vue'
import {newer,project,type Release} from '../release'
import icon from '../../../src-tauri/gen/android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png'

type Bridge={androidVersion():string;openProject(release:boolean):boolean}
const bridge=(window as unknown as {JMGallery?:Bridge}).JMGallery
const current=ref(''),busy=ref(false),target=ref(''),notice=ref(''),link=ref('')
try{current.value=bridge?.androidVersion()||''}catch{ /* unavailable outside Android */ }
let live=true
onBeforeUnmount(()=>{live=false})
const errors:Record<string,string>={
  rate:'GitHub 限流或拒绝访问，请稍后再试',missing:'未找到可用的正式发布',
  timeout:'连接 GitHub 超时，请稍后重试',network:'无法连接 GitHub，请检查网络',
  github:'GitHub 服务异常，请稍后再试',apk:'最新发布没有可用的 Android ARM64 安装包',
  format:'无法识别 Android 版本格式',conflict:'Android 安装包与发布版本不一致，无法确认更新'
}
async function check(){
  if(busy.value||target.value)return
  if(!current.value){notice.value='无法读取当前 Android 版本';return}
  busy.value=true
  notice.value=link.value=''
  try{
    const release=await invoke<Release>('android_release')
    if(!live)return
    target.value=newer(current.value,release)
    if(!target.value)notice.value='当前已是最新版本'
  }catch(e){notice.value=errors[e instanceof Error?e.message:String(e)]||'检查更新失败，请稍后重试'}
  finally{busy.value=false}
}
function open(release:boolean){
  target.value=notice.value=link.value=''
  try{if(bridge?.openProject(release))return}catch{ /* offer a selectable link */ }
  notice.value='无法打开浏览器，请长按复制链接'
  link.value=project+(release?'/releases/latest':'')
}
</script>
<template>
<div class="ref-title"><h2>关于软件</h2></div>
<div class="about">
  <div class="identity"><img :src="icon" width="52" height="52" alt=""/>
    <div><b>JMComic Shelf Refine</b><small>Android · {{current||'版本未知'}}</small></div>
  </div>
  <p>基于 JMComic-Shelf 独立扩展，支持快速浏览、漫画与小说阅读、多账号管理、收藏总览和 AI 搜索。</p>
  <p>在书架手动导入桌面档案，数据单向同步到手机。移动端专注于快速浏览和数据同步，更强大的管理能力请使用桌面端。</p>
  <button class="ref-field" @click="open(false)">GitHub 项目主页 ↗</button>
  <button class="ref-primary" :disabled="busy" @click="check">{{busy?'正在检查…':'检查更新'}}</button>
  <p role="status">{{notice}}</p><div v-if="link" class="copy">{{link}}</div>
</div>
<MobileSheet :showing="!!target" title="检查到新版本，是否更新？" @update:showing="target=''">
  <p>当前版本 {{current}} → Android {{target}}</p>
  <p>将在外部浏览器打开 GitHub 发布页，请自行下载安装包。</p>
  <button class="ref-field" @click="target=''">取消</button>
  <button class="ref-primary" @click="open(true)">前往发布页</button>
</MobileSheet>
</template>
<style scoped>
.identity{display:flex;gap:12px;align-items:center}
small{display:block;margin-top:4px;opacity:.75}
button{width:100%;margin-top:8px}
.copy{user-select:text;-webkit-user-select:text;overflow-wrap:anywhere}
</style>
