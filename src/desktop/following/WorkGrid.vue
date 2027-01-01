<script setup lang="ts">
import { reactive } from 'vue'
import { PhBookOpen } from '@phosphor-icons/vue'
import { openComicDetail } from '../../openComicDetail'
import { coverThumbUrl } from '../../reader/protocol'
import { openComicMenu } from '../../components/comicActions'
import type { Work } from '../../shared/authorWorks'
import { t } from '../../i18n'

defineProps<{ books: (Work & { sources?: string[] })[]; feed?: boolean }>()
defineEmits<{ author: [name: string] }>()
const broken = reactive(new Set<number>())
function date(seconds: number | null) {
  if (!seconds || seconds < 0) return ''
  const d = new Date(seconds < 1e12 ? seconds * 1000 : seconds)
  return isNaN(+d) ? '' : [d.getFullYear(), String(d.getMonth()+1).padStart(2,'0'), String(d.getDate()).padStart(2,'0')].join('-')
}
</script>

<template>
  <div class="work-grid">
    <article v-for="book in books" :key="book.id" :data-jm="book.id"
      @contextmenu="openComicMenu($event, { id: book.id, title: book.name, author: book.author })">
      <button type="button" class="open-work" :title="book.name + ' · JM' + book.id" @click="openComicDetail(book.id)">
        <span class="cover">
          <img v-if="!broken.has(book.id)" :src="coverThumbUrl(book.id)" loading="lazy" alt="" @error="broken.add(book.id)" />
          <span v-else class="missing"><PhBookOpen :size="26"/>JM{{ book.id }}</span>
        </span>
        <span class="work-title">{{ book.name }}</span>
      </button>
      <div v-if="feed" class="credits">
        <button v-for="name in book.sources" :key="name" type="button" :title="name" @click="$emit('author', name)">{{ name }}</button>
      </div>
      <small :title="date(book.updateAt) ? t('following.date', { date: date(book.updateAt) }) : ''">
        JM{{ book.id }}<span v-if="feed && date(book.updateAt)"> · {{ date(book.updateAt) }}</span>
      </small>
    </article>
  </div>
</template>

<style scoped>
.work-grid { display:grid; gap:20px 14px; grid-template-columns:repeat(var(--columns), minmax(0,1fr)); }
article { min-width:0; }
button { display:block; cursor:pointer; background:none; color:inherit; border:0; padding:0; text-align:left; max-width:100%; }
.open-work { width:100%; }
.cover { display:grid; overflow:hidden; aspect-ratio:3/4; background:var(--shell-side); border-radius:8px; place-items:center; }
img { width:100%; height:100%; min-height:0; object-fit:cover; transition:transform .17s; }
.open-work:hover img { transform:scale(1.035) }
.work-title { margin:7px 0 2px; overflow:hidden; display:-webkit-box; -webkit-box-orient:vertical; -webkit-line-clamp:2; overflow-wrap:anywhere; font-size:14px; line-height:1.45; font-weight:600; }
.credits { display:flex; flex-wrap:wrap; gap:0 6px; font-size:13px; color:var(--shell-dim); }
.credits button { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
button:hover { color:var(--shell-hot); }
small,.missing { font-size:12px; color:var(--shell-dim); font-variant-numeric:tabular-nums; }
.missing { display:grid; gap:5px; justify-items:center; }
</style>
