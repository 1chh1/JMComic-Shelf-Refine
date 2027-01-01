<script setup lang="ts">
import { coverThumbUrl } from '../../reader/protocol'
import type { Work } from '../../shared/authorWorks'
import type { ScreenTarget, MobileScreen } from '../useNavStack'
import ComicGridCard from './ComicGridCard.vue'

defineProps<{books:(Work & {sources?:string[]})[]; feed?:boolean}>()
defineEmits<{navigate:[screen:MobileScreen,target:ScreenTarget]}>()
function date(seconds:number | null) {
  if (!seconds || seconds < 0) return ''
  const d = new Date(seconds < 1e12 ? seconds * 1000 : seconds)
  if (isNaN(+d)) return ''
  return [d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-')
}
</script>

<template>
  <div class="follow-books">
    <article v-for="book in books" :key="book.id" :data-jm="book.id">
      <ComicGridCard :title="book.name" :image="coverThumbUrl(book.id)"
        @select="$emit('navigate','detail',{comicId:book.id,title:book.name})"/>
      <template v-if="feed">
        <button v-for="name in book.sources" :key="name" type="button" class="credit"
          @click="$emit('navigate','authorWorks',{authorName:name})">{{name}}</button>
      </template>
      <small>JM{{book.id}}</small>
      <small v-if="feed && date(book.updateAt)">{{date(book.updateAt)}}</small>
    </article>
  </div>
</template>

<style scoped>
.follow-books { display:grid; grid-template-columns:repeat(var(--follow-cols,3),minmax(0,1fr)); gap:16px 10px; align-items:start }
article { display:flex; flex-direction:column; min-width:0 }
article :deep(.comic-card) { width:100%; align-items:stretch; gap:6px; }
article :deep(.title) { font-size:13px; line-height:1.4; height:auto; overflow-wrap:anywhere; color:var(--m-ink, #20232b) }
article :deep(.cover) { border-radius:9px }
article button.credit { text-align:left; font-size:12px; font-weight:500; padding:6px 0; min-height:34px; color:var(--m-accent, #b24918); white-space:nowrap; text-overflow:ellipsis; overflow:hidden }
small { color:var(--m-muted, #737987); font-size:11px; overflow-wrap:anywhere; line-height:1.55; font-variant-numeric:tabular-nums }
</style>
