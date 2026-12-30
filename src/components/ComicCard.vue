<script setup lang="ts">
import { computed, ref } from 'vue'
import { NSpin } from 'naive-ui'
import BookmarkBadge from './BookmarkBadge.vue'
import { CategoryRespData, CategorySubRespData } from '../bindings.ts'
import { openComicDetail } from '../openComicDetail.ts'
import { useStore } from '../store.ts'
import IconButton from './IconButton.vue'
import FavoriteButton from './FavoriteButton.vue'
import AuthorLinks from './AuthorLinks.vue'
import { localCoverUrl } from '../reader/protocol.ts'
import { PhDotsThree, PhBookOpen, PhDownloadSimple, PhFileZip, PhFolderOpen, PhTag } from '@phosphor-icons/vue'
import { hoverCover, unhoverCover } from './coverPreview.ts'
import { ComicLayout } from '../types.ts'
import { useI18n } from '../i18n.ts'
import { openComicMenu, useComicActions } from './comicActions.ts'
import { openClassificationEditor } from '../localClassification.ts'

const store = useStore()
const { t } = useI18n()
const actions = useComicActions()

const props = withDefaults(
  defineProps<{
    selectCard?: () => void
    selected?: boolean
    overviewFolder?: import('../bindings.ts').FavoriteFolderRespData
    comicId: number
    comicTitle: string
    comicAuthor: string
    comicCategory: CategoryRespData
    comicCategorySub: CategorySubRespData
    comicDownloaded: boolean
    comicDownloadDir: string
    isFavorite?: boolean
    layout?: ComicLayout
  }>(),
  { layout: 'list', isFavorite: false },
)

/// 正在取详情：卡片上盖一层 spinner，同时挡住重复点击（连点只发一次 get_comic）
const picking = ref(false)
/// 正在打开阅读器：同一个目标打开过程中按钮禁用 + spinner
const openingReader = computed(() => store.isOpeningReader({ comicId: props.comicId }))

async function pickComic() {
  if (picking.value) {
    return
  }
  picking.value = true
  try {
    await openComicDetail(props.comicId)
  } finally {
    picking.value = false
  }
}

function showContext(event: MouseEvent) {
  openComicMenu(event, {
    id: props.comicId, title: props.comicTitle, author: props.comicAuthor,
    favorite: props.isFavorite, folder: props.overviewFolder,
    directory: props.comicDownloaded ? props.comicDownloadDir : undefined,
    select: props.selectCard, selected: props.selected,
  })
}

function readComic() {
  // 没下载过也能开：后端会走在线阅读
  // 打开过程中再点直接忽略（store 里也按目标去重，双保险）
  if (openingReader.value) {
    return
  }
  void store.openReader({ comicId: props.comicId })
}

/// 网格模式下封面已经够大，不需要悬停预览
function onCoverPointerEnter(event: PointerEvent) {
  if (props.layout !== 'list' || !store.coverPreview) {
    return
  }
  hoverCover(event.currentTarget as HTMLElement)
}
</script>

<template>
  <article class="comic-card group relative" :class="['comic-' + layout, { selected }]" @contextmenu="showContext">
    <div class="comic-cover">
      <img class="cursor-pointer" :data-cover-id="comicId" :data-cover-dir="comicDownloadDir"
        loading="lazy" :src="localCoverUrl(comicId, comicDownloadDir)" alt="" referrerpolicy="no-referrer"
        @click="pickComic" @pointerenter="onCoverPointerEnter" @pointerleave="unhoverCover" />
      <slot name="cover-overlay" />
      <BookmarkBadge :id="comicId" :favorite="isFavorite" class="cursor-pointer" @click="pickComic" />
    </div>
    <div class="comic-info">
      <div class="flex items-start gap-1">
        <button type="button" class="comic-title line-clamp-2" :title="comicTitle" @click="pickComic">{{ comicTitle }}</button>
        <button type="button" class="comic-more" aria-haspopup="menu" :title="t('interface.moreActions')"
          :aria-label="t('interface.moreActions')" @click.stop="showContext">
          <PhDotsThree :size="20" weight="bold" />
        </button>
      </div>
      <div class="comic-meta">
        <author-links v-if="comicAuthor" class="truncate" :author="comicAuthor" />
        <span class="shrink-0">JM{{ comicId }}</span>
      </div>
      <div v-if="layout === 'list'" class="comic-meta truncate">
        {{ t('comic.category') }}{{ comicCategory.title }} {{ comicCategorySub.title }}
      </div>
    </div>
    <div class="comic-dock" @click.stop>
      <slot name="extra-actions" />
      <IconButton :title="t('comic.read')" :disabled="openingReader" :aria-busy="openingReader" @click="readComic">
        <n-spin v-if="openingReader" :size="14" />
        <PhBookOpen v-else :size="20" />
      </IconButton>
      <FavoriteButton :comic-id="comicId" :comic-title="comicTitle" :comic-author="comicAuthor"
        :is-favorite="isFavorite" :overview-folder="overviewFolder" />
      <IconButton class="dock-secondary" :title="t('classification.editComic')" :aria-label="t('classification.editComic')"
        @click="openClassificationEditor(comicId, comicTitle, comicAuthor)">
        <PhTag :size="20" />
      </IconButton>
      <IconButton class="dock-secondary" :title="t('comic.downloadAllChapters')" @click="actions.download(comicId)">
        <PhDownloadSimple :size="20" />
      </IconButton>
      <IconButton class="dock-file" :title="t('comic.exportCbzDirect')" @click="actions.exportCbz(comicId)">
        <PhFileZip :size="20" />
      </IconButton>
      <IconButton v-if="comicDownloaded" class="dock-file" :title="t('comic.openDownloadDir')" @click="actions.openDir(comicDownloadDir)">
        <PhFolderOpen :size="20" />
      </IconButton>
    </div>
    <div v-if="picking" class="absolute inset-0 z-10 flex items-center justify-center rounded bg-white/60" aria-busy="true">
      <n-spin :size="16" />
    </div>
  </article>
</template>

<style scoped>
.comic-card { display: grid; min-width: 0; align-content: start; color: var(--shell-ink); }
.comic-grid { container-type: inline-size; grid-template-columns: minmax(0, 1fr); }
.comic-cover { grid-area: 1 / 1; position: relative; aspect-ratio: 3/4; width: 100%; }
.selected .comic-cover { outline: 2px solid var(--shell-accent); outline-offset: 1px; }
.comic-grid .comic-info { grid-area: 2 / 1; margin-top: 8px; }
.comic-info { min-width: 0; }
.comic-title, .comic-more { padding: 0; background: none; border: none; cursor: pointer; }
.comic-title { flex: 1; min-width: 0; text-align: left; overflow-wrap: anywhere; }
.comic-more { display: grid; place-items: center; color: var(--shell-dim); width: 22px; height: 22px; border-radius: 6px; }
.comic-more:hover { background: var(--shell-hover); color: var(--shell-hot); }
.comic-meta { display: flex; align-items: center; color: var(--shell-dim); font-size: 12px; gap: 6px; margin-top: 3px; }
.comic-meta span + span::before { content: '·'; margin-right: 6px; }
.comic-list { grid-template-columns: 84px minmax(0, 1fr); column-gap: 14px; border-bottom: 1px solid var(--shell-line); padding: 6px 4px 12px; }
.comic-list .comic-cover { grid-row: 1 / 3; align-self: start; }
.comic-list .comic-title { font-size: 16px; }
.comic-dock { display: flex; align-items: center; align-self: end; }
.comic-list .comic-dock { justify-content: flex-end; flex-wrap: wrap; gap: 4px; }
.comic-grid .comic-dock {
  grid-area: 1 / 1; position: relative; z-index: 2; margin: 5px; border-radius: 7px;
  height: 32px; justify-content: space-evenly; background: #101117db;
  opacity: 0; pointer-events: none; transition: opacity .15s;
}
.comic-grid:is(:hover,:focus-within) .comic-dock { opacity: 1; pointer-events: auto; }
.comic-grid:is(:hover,:focus-within) :deep(.shelf-bookmark) { bottom: 42px; }
.comic-grid .comic-dock :deep(.icon-button) { color: white; padding: 3px; }
.comic-grid .comic-dock :deep(.icon-button:hover) { background: var(--shell-accent); }
/* Smaller covers keep every action available via the title menu. */
@container (width < 170px) {
  .comic-dock .dock-file { display: none; }
}
@container (width < 118px) {
  .comic-dock .dock-secondary, .comic-meta span + span { display: none; }
  .comic-title { font-size: 13px; }
}
@container (width < 80px) {
  .comic-grid .comic-dock { grid-area: 2 / 1; margin: 3px 0 0; height: 28px; }
  .comic-grid .comic-info { grid-row: 3; margin-top: 3px; }
  .comic-grid:is(:hover,:focus-within) :deep(.shelf-bookmark) { bottom: 4px; }
  .comic-grid .comic-dock :deep(.icon-button) { padding: 1px; }
}
</style>
