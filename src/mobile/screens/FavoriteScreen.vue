<script setup lang="ts">
import {ref,watch,onMounted} from 'vue'
import {commands,type GetFavoriteResult} from '../../bindings'
import {useStore} from '../../store'
import {coverThumbUrl} from '../../reader/protocol'
import ComicGrid from '../components/ComicGrid.vue'
import ComicGridCard from '../components/ComicGridCard.vue'
import MobilePager from '../components/MobilePager.vue'
import {useScreenScroll} from '../useScrollHost'
import type {DetailTarget} from '../useNavStack'
import {useMessage} from 'naive-ui'
import ResourceLibrary from './ResourceLibrary.vue'
import {temporaryActive} from '../library'
import ArchiveScreen from './ArchiveScreen.vue'
import {archive,refreshLibrary,overviewActive,busy,write,jumpToBook} from '../library'
const msg=useMessage()
const emit=defineEmits<{navigate:[screen:'detail',target:DetailTarget];login:[]}>()
const store=useStore(),folder=ref(0),page=ref(1),result=ref<GetFavoriteResult>(),loading=ref(false),failed=ref(false)
const {scrollToTop}=useScreenScroll()
let generation=0
async function load(p=1){
 const run=++generation,uid=store.userProfile?.uid
 if(!uid){result.value=undefined;loading.value=false;return}
 loading.value=true;failed.value=false
 try{
  const r=await commands.getFavoriteFolder(folder.value,p,'FavoriteTime')
  if(run!==generation||uid!==store.userProfile?.uid)return
  if(r.status==='error')throw Error()
  result.value=r.data;page.value=p;scrollToTop()
 }catch{if(run===generation)failed.value=true}finally{if(run===generation)loading.value=false}
}
watch(()=>store.userProfile?.uid,()=>{folder.value=0;result.value=undefined;if(!overviewActive.value)void load()},{immediate:true})
onMounted(()=>void refreshLibrary())
watch(overviewActive,v=>{scrollToTop();if(v){if(!archive.value)void refreshLibrary()}else void load(page.value)})
function locate(id:number){overviewActive.value=true;jumpToBook.value=id}
async function add(id:number){
 const uid=store.userProfile?.uid
 if(!uid)return
 try{await write({kind:'add',id,uid});msg.success('已加入本机总览，可在总览编辑标签和简介')}
 catch(e){msg.error(String(e))}
}
watch(()=>store.favoriteChange,()=>{if(!overviewActive.value)void load(page.value)})
</script>
<template><section class="ref-page">
<div class="discover-tabs"><button :class="{active:!temporaryActive && overviewActive}" @click="temporaryActive=false;overviewActive=true">收藏总览</button><button :class="{active:!temporaryActive && !overviewActive}" @click="temporaryActive=false;overviewActive=false">当前收藏</button><button :class="{active:temporaryActive}" @click="temporaryActive=true">临时收藏</button></div>
<ResourceLibrary v-if="temporaryActive" tab="临时收藏" @detail="emit('navigate','detail',$event)"/>
<ArchiveScreen v-show="!temporaryActive && overviewActive" @navigate="(screen,target)=>emit('navigate',screen,target)"/>
<div v-show="!temporaryActive && !overviewActive">
<div class="ref-title"><h2>在线收藏</h2><button :disabled="loading" @click="load(page)">刷新</button></div>
<div v-if="!store.userProfile" class="ref-empty">登录后查看当前账号的在线收藏<br><button class="ref-primary" @click="emit('login')">登录账号</button></div>
<template v-else>
<select v-model.number="folder" :disabled="loading" class="ref-field" @change="load()"><option :value="0">全部收藏</option><option v-for="f in result?.folderList" :key="f.FID" :value="Number(f.FID)">{{f.name}}</option></select>
<div v-if="failed || loading || !result?.list.length" class="ref-empty">{{loading?'正在加载…':failed?'读取失败，请检查线路后刷新':'暂无收藏'}}</div>
<template v-else><ComicGrid><div v-for="c in result.list" :key="c.id" style="min-width:0"><ComicGridCard :title="c.name" :author="c.author" :image="coverThumbUrl(c.id)" @select="emit('navigate','detail',{comicId:c.id,title:c.name})"/>
<button style="width:100%;font-size:12px;color:#b24918;padding:8px 0;background:#fff3eb;border-radius:9px;margin-top:6px" :disabled="busy" @click="archive?.comics[c.id]?.sources[store.userProfile.uid]?.favorite?.confirmed?locate(c.id):add(c.id)">{{archive?.comics[c.id]?.sources[store.userProfile.uid]?.favorite?.confirmed?'查看总览':'＋ 加入总览'}}</button>
</div></ComicGrid>
<MobilePager :page="page" :page-count="Math.max(1,Math.ceil(result.total/(result.count||40)))" @update:page="load"/></template>
</template></div></section></template>