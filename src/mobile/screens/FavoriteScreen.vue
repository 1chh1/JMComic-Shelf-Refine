<script setup lang="ts">
import { useTabSwipe } from '../usePagerSwipe'
import {computed,ref,watch,onMounted,onBeforeUnmount} from 'vue'
import {commands,type GetFavoriteResult} from '../../bindings'
import {useStore} from '../../store'
import {coverThumbUrl} from '../../reader/protocol'
import ComicGrid from '../components/ComicGrid.vue'
import ComicGridCard from '../components/ComicGridCard.vue'
import MobilePager from '../components/MobilePager.vue'
import {useScreenScroll} from '../useScrollHost'
import {useRootBack,type ScreenTarget,type MobileScreen} from '../useNavStack'
import FollowingScreen from './FollowingScreen.vue'
import {useMessage} from 'naive-ui'
import ResourceLibrary from './ResourceLibrary.vue'
import {temporaryActive,followingActive} from '../library'
import ArchiveScreen from './ArchiveScreen.vue'
import {archive,refreshLibrary,overviewActive,busy,write,jumpToBook} from '../library'
const msg=useMessage()
defineProps<{active:boolean}>()
const emit=defineEmits<{navigate:[screen:MobileScreen,target?:ScreenTarget];login:[]}>()
const store=useStore(),folder=ref(0),page=ref(1),result=ref<GetFavoriteResult>(),loading=ref(false),failed=ref(false)
const {scrollToTop}=useScreenScroll()
const selectedTab=computed(()=>followingActive.value?3:temporaryActive.value?2:overviewActive.value?0:1)
let generation=0
async function load(p=1){
 const run=++generation,uid=store.userProfile?.uid
 if(!uid){result.value=undefined;loading.value=false;return}
 loading.value=true;failed.value=false
 try{
  const r=await commands.getFavoriteFolder(folder.value,p,'FavoriteTime')
  if(run!==generation||uid!==store.userProfile?.uid)return
  if(r.status==='error')throw Error()
  result.value=r.data;page.value=p;if(!followingActive.value&&!temporaryActive.value&&!overviewActive.value)scrollToTop()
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
useTabSwipe('favorite',selectedTab,4,selectShelf,()=>busy.value)
function selectShelf(index:number){
 followingActive.value=index===3
 if(!followingActive.value){
  temporaryActive.value=index===2
  if(index<2)overviewActive.value=index===0
 }
 scrollToTop()
}
useRootBack('favorite',()=>{
 if(!followingActive.value)return false
 followingActive.value=false
 scrollToTop()
 return true
})
onBeforeUnmount(()=>{followingActive.value=false})
</script>
<template><section class="ref-page">
<div class="discover-tabs shelf-tabs">
  <button v-for="(name,i) in ['收藏总览','当前收藏','临时收藏','我的关注']" :key="name"
    :class="{active:selectedTab===i}" :aria-pressed="selectedTab===i" @click="selectShelf(i)">{{name}}</button>
</div>
<FollowingScreen v-if="followingActive" :active="active" @navigate="(s,target)=>emit('navigate',s,target)" @login="emit('login')"/>
<ResourceLibrary v-if="!followingActive && temporaryActive" tab="临时收藏" @detail="emit('navigate','detail',$event)"/>
<ArchiveScreen v-show="!followingActive && !temporaryActive && overviewActive" @navigate="(screen,target)=>emit('navigate',screen,target)"/>
<div v-show="!followingActive && !temporaryActive && !overviewActive">
<div class="ref-title"><h2>在线收藏</h2><button :disabled="loading" @click="load(page)">刷新</button></div>
<div v-if="!store.userProfile" class="ref-empty">登录后查看当前账号的在线收藏<br><button class="ref-primary" @click="emit('login')">登录账号</button></div>
<template v-else>
<select v-model.number="folder" :disabled="loading" class="ref-field" @change="load()"><option :value="0">全部收藏</option><option v-for="f in result?.folderList" :key="f.FID" :value="Number(f.FID)">{{f.name}}</option></select>
<div v-if="failed || loading || !result?.list.length" class="ref-empty">{{loading?'正在加载…':failed?'读取失败，请检查线路后刷新':'暂无收藏'}}</div>
<template v-else><ComicGrid><div v-for="c in result.list" :key="c.id" style="min-width:0">
<!-- 卡片和总览按钮共用一列，作者为空时也保留一行。 -->
<ComicGridCard class="favorite-card" :title="c.name" :author="c.author || '\u00a0'" :image="coverThumbUrl(c.id)" @select="emit('navigate','detail',{comicId:c.id,title:c.name})"/>
<button style="width:100%;font-size:12px;color:var(--m-accent,#b24918);padding:8px 0;background:var(--m-tint,#fff3eb);border-radius:9px;margin-top:6px" :disabled="busy" @click="archive?.comics[c.id]?.sources[store.userProfile.uid]?.favorite?.confirmed?locate(c.id):add(c.id)">{{archive?.comics[c.id]?.sources[store.userProfile.uid]?.favorite?.confirmed?'查看总览':'＋ 加入总览'}}</button>
</div></ComicGrid>
<MobilePager :page="page" :page-count="Math.max(1,Math.ceil(result.total/(result.count||40)))" @update:page="load"/></template>
</template></div></section></template>

<style scoped>
.favorite-card {
  width: 100%;
  overflow-wrap: anywhere;
}
</style>
