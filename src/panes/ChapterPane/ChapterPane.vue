<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { commands } from '../../bindings.ts'
import { useBookmark } from '../../bookmarks.ts'
import { useStore } from '../../store.ts'
import { PhBookOpen, PhChatCircleDots, PhFolderOpen } from '@phosphor-icons/vue'
import IconButton from '../../components/IconButton.vue'
import AuthorLinks from '../../components/AuthorLinks.vue'
import TagLinks from '../../components/TagLinks.vue'
import FollowButton from '../../desktop/following/FollowButton.vue'
import NovelDetail from './components/NovelDetail.vue'
import CommentDrawer from '../../reader/CommentDrawer.vue'
import type { CommentTarget } from '../../comments/useComments.ts'
import ChapterDownloadPanel from './components/ChapterDownloadPanel.vue'
import ChapterExportPanel from './components/ChapterExportPanel.vue'
import FavoriteButton from '../../components/FavoriteButton.vue'
import { openClassificationEditor } from '../../localClassification.ts'
import { NButton, NEmpty, NIcon, useMessage } from 'naive-ui'
import { localCoverUrl } from '../../reader/protocol.ts'
import { getProgress, progressLabel } from '../../reader/progress.ts'
import { useI18n } from '../../i18n.ts'
import { openReaderForComic } from '../../reader/localReader.ts'
import { openComicDetail } from '../../openComicDetail.ts'

export type ChapterPaneMode = 'download' | 'export'

defineProps<{ personal?: { alias: string; description: string; customTags: string[] } }>()
defineEmits<{ edit: [id: number]; related: [id: number] }>()
const store = useStore()
const favorite = ref<InstanceType<typeof FavoriteButton>>()
const info = ref(true)
const { state } = useBookmark(() => store.pickedComic?.id ?? 0, () => !!store.pickedComic?.is_favorite)
const { t } = useI18n()
const message = useMessage()

const chapterPaneMode = ref<ChapterPaneMode>('download')

/// 详情页的评论抽屉（这本漫画）；浏览历史在顶部页签里
const commentsShowing = ref<boolean>(false)
const commentTarget = computed<CommentTarget | undefined>(() =>
  store.pickedComic === undefined ? undefined : { kind: 'comic', id: store.pickedComic.id },
)
/// 评论抽屉的章节表：详情页有完整章节列表（带 chapterId），可直接切到任意一话
const commentChapters = computed(() =>
  (store.pickedComic?.chapterInfos ?? []).map((info) => ({ title: info.chapterTitle, id: info.chapterId })),
)
/// 默认看读到的那一话；没有进度就是第 1 话
const commentChapterIndex = computed(() => {
  const comic = store.pickedComic
  return comic === undefined ? 0 : (getProgress(comic.id)?.chapter ?? 0)
})

/// 点禁漫号复制，方便贴到浏览器或反馈里
async function copyComicId() {
  const id = store.pickedComic?.id
  if (id === undefined) {
    return
  }
  try {
    await navigator.clipboard.writeText(String(id))
    message.success(t('common.copied'))
  } catch {
    message.error(t('common.copyFailed'))
  }
}

watch(
  () => store.pickedComic,
  () => {
    chapterPaneMode.value = 'download'
  },
)


/// 收藏状态等变了以后重取一次详情：仍走唯一入口 openComicDetail，不再维护第二套取详情逻辑
async function reloadPickedComic() {
  if (store.pickedComic === undefined) {
    return
  }
  await openComicDetail(store.pickedComic.id)
}

/// 上次读到哪儿（有进度时按钮就显示「继续阅读」）
const progressText = computed(() => {
  const comic = store.pickedComic
  if (comic === undefined) {
    return ''
  }
  const progress = getProgress(comic.id)
  return progress === undefined ? '' : progressLabel(progress)
})
const readTitle = computed(() =>
  progressText.value === ''
    ? t('comic.openReader')
    : t('comic.continueReading', { title: progressText.value }),
)
/// 这本漫画的阅读器是不是正在打开：按钮转圈 + 禁用，连点只走一次
const openingReader = computed(() =>
  store.pickedComic === undefined
    ? false
    : store.isOpeningReader({ comicId: store.pickedComic.id }),
)

/// 阅读：和本地库存卡片走同一个入口——下载过 / 导出过 cbz 就先本地读，都没有才在线读；
/// 阅读器自己会恢复到上次读到的位置
async function readComic() {
  const comic = store.pickedComic
  if (comic === undefined || openingReader.value) {
    return
  }
  await openReaderForComic(comic)
}

async function showComicDownloadDirInFileManager() {
  if (store.pickedComic === undefined) {
    return
  }

  const comicDownloadDir = store.pickedComic.comicDownloadDir
  if (comicDownloadDir === undefined || comicDownloadDir === null) {
    console.error(t('comic.dirUndefined'))
    return
  }

  const result = await commands.showPathInFileManager(comicDownloadDir)
  if (result.status === 'error') {
    console.error(result.error)
  }
}
</script>

<template>
  <div class="h-full flex flex-col box-border">
    <!-- Both media types share the same overlay. -->
    <novel-detail v-if="store.pickedNovel !== undefined" :novel="store.pickedNovel" />
    <n-empty v-else-if="store.pickedComic === undefined" :description="t('comic.selectComic')" />
    <template v-else>
      <div class="detail-book">
        <img
          class="detail-cover"
          :src="localCoverUrl(store.pickedComic.id, store.pickedComic.comicDownloadDir)"
          alt=""
          referrerpolicy="no-referrer" />
        <div class="detail-meta">
          <span class="font-bold text-lg line-clamp-2">{{ personal?.alias || store.pickedComic.name }}</span>
          <small v-if="personal?.alias" class="text-gray-500">{{ store.pickedComic.name }}</small>
          <div class="flex flex-wrap items-center gap-2">
            <author-links class="text-red" :author="store.pickedComic.author" />
            <FollowButton :author="store.pickedComic.author" :key="store.pickedComic.id" />
            <!-- 禁漫号：靠右显示，便于复制到浏览器或反馈时引用 -->
            <span
              class="ml-auto cursor-pointer text-xs text-gray-500 transition-colors hover:text-blue-5"
              :title="t('common.clickToCopy')"
              @click="copyComicId">
              JM{{ store.pickedComic.id }}
            </span>
          </div>
          <span class="text-gray detail-tags"><tag-links :tags="store.pickedComic.tags" /></span>
          <div class="flex flex-wrap items-center gap-2 mt-auto">
            <n-button
              size="small"
              type="primary"
              secondary
              :title="readTitle"
              :loading="openingReader"
              :disabled="openingReader"
              @click="readComic">
              <template #icon>
                <n-icon>
                  <PhBookOpen />
                </n-icon>
              </template>
              {{ progressText === '' ? t('comic.read') : t('comic.continue') }}
            </n-button>
            <span v-if="progressText !== ''" class="text-xs text-gray-500">{{ progressText }}</span>
            <FavoriteButton ref="favorite"
              :comic-id="store.pickedComic.id"
              :comic-title="store.pickedComic.name"
              :comic-author="store.pickedComic.author.join('、')"
              :is-favorite="store.pickedComic.is_favorite"
              variant="button"
              @favorite-changed="reloadPickedComic" />
            <n-button
              size="small"
              @click="openClassificationEditor(store.pickedComic.id, store.pickedComic.name, store.pickedComic.author)">
              {{ t('classification.editComic') }}
            </n-button>
            <n-button size="small" @click="commentsShowing = true">
              <template #icon>
                <n-icon>
                  <PhChatCircleDots />
                </n-icon>
              </template>
              {{ t('common.comments') }}
            </n-button>
            <IconButton
              v-if="store.pickedComic.isDownloaded"
              class="ml-auto"
              :title="t('comic.openDownloadDir')"
              @click="showComicDownloadDirInFileManager">
              <PhFolderOpen :size="24" />
            </IconButton>
          </div>
        </div>
      </div>

      <div class="detail-actions">
        <span class="detail-owners" :class="state.color" :title="state.hint">
          {{ state.color ? t('marks.' + state.color) : t('detail.unknown') }}
        </span>
        <n-button size="small" :disabled="favorite?.acting || favorite?.syncing" @click="favorite?.onFavoriteSelect('cross')">
          {{ t('cross.title') }}
        </n-button>
      </div>
      <div class="detail-tabs">
        <button type="button" :aria-pressed="info" @click="info = true">{{ t('detail.info') }}</button>
        <button type="button" :aria-pressed="!info" @click="info = false">{{ t('detail.chapters') }} · {{ store.pickedComic.chapterInfos.length }}</button>
      </div>
      <div v-show="info" class="detail-info">
        <template v-if="personal">
          <div class="flex items-center justify-between">
            <strong>{{ t('detail.mine') }}</strong>
            <n-button size="tiny" text type="primary" @click="$emit('edit', store.pickedComic.id)">{{ t('note.edit') }}</n-button>
          </div>
          <p>{{ personal.description || '—' }}</p>
          <div class="flex flex-wrap gap-1 mb-5"><span v-for="tag in personal.customTags" :key="tag" class="personal-tag">{{ tag }}</span></div>
        </template>
        <strong>{{ t('detail.description') }}</strong>
        <p>{{ store.pickedComic.description || '—' }}</p>
        <template v-if="store.pickedComic.related_list?.length">
          <strong>{{ t('detail.related') }}</strong>
          <div class="related-books">
            <button v-for="item in store.pickedComic.related_list" type="button" :key="item.id"
              @click="$emit('related', Number(item.id))">
              <img :src="localCoverUrl(Number(item.id))" loading="lazy" alt="" />
              <span class="line-clamp-2">{{ item.name }}</span>
            </button>
          </div>
        </template>
      </div>
      <div v-show="!info" class="chapter-panels">
      <ChapterDownloadPanel
        v-if="chapterPaneMode === 'download'"
        class="min-h-0"
        v-model:chapter-pane-mode="chapterPaneMode"
        :reload="reloadPickedComic" />
      <ChapterExportPanel
        v-else
        class="min-h-0"
        v-model:chapter-pane-mode="chapterPaneMode"
        :reload="reloadPickedComic" />

      </div>
      <CommentDrawer
        v-if="commentTarget !== undefined"
        v-model:showing="commentsShowing"
        :target="commentTarget"
        :chapters="commentChapters"
        :chapter-index="commentChapterIndex" />
    </template>
  </div>
</template>


<style scoped>
.detail-book { display: flex; gap: 18px; padding: 9px; flex: none; align-items: flex-start; max-height: 37vh; overflow: auto; }
.detail-cover { width: 29%; max-width: 184px; aspect-ratio: 3/4; object-fit: cover; border-radius: 9px; box-shadow: var(--shell-shadow); }
.detail-meta { display: flex; flex: 1; min-width: 0; flex-direction: column; gap: 11px; overflow-wrap: anywhere; }
.detail-tags { font-size: 13px; max-height: 82px; overflow: auto; }
.detail-actions, .detail-tabs { flex: none; margin: 0 9px; display: flex; align-items: center; gap: 20px; border-bottom: 1px solid var(--shell-line); }
.detail-actions { justify-content: space-between; padding: 12px 0; }
.detail-owners { font-size: 13px; color: var(--shell-dim); }
.detail-owners.orange { color: var(--ui-owner, var(--shell-hot)); }
.detail-owners.blue { color: var(--ui-other, #3886d9); }
.detail-owners.purple { color: var(--ui-multi, #a271ea); }
.detail-tabs button { cursor: pointer; padding: 12px 0; border: none; border-bottom: 2px solid transparent; background: transparent; color: var(--shell-dim); font: inherit; }
.detail-tabs button[aria-pressed=true] { border-color: var(--shell-accent); color: var(--shell-hot); font-weight: 600; }
.detail-info { padding: 18px 9px; overflow: auto; min-height: 0; }
.detail-info p { margin: 9px 0 17px; line-height: 1.8; color: var(--shell-dim); white-space: pre-line; overflow-wrap: anywhere; }
.personal-tag { border-radius: 5px; background: var(--shell-tint); color: var(--shell-hot); font-size: 12px; padding: 2px 7px; }
.related-books { display: grid; grid-template-columns: repeat(auto-fill, minmax(104px, 1fr)); gap: 12px; margin-top: 10px; }
.related-books button { border: 0; background: none; text-align: left; padding: 0; cursor: pointer; align-self: start; color: inherit; }
.related-books button:hover { color: var(--shell-hot); }
.related-books img { width: 100%; aspect-ratio: 3/4; object-fit: cover; border-radius: 7px; }
.chapter-panels { display: flex; flex-direction: column; flex: 1; min-height: 190px; }
.chapter-panels :deep(.select-none.pt-2) { flex-wrap: wrap; flex-shrink: 0; }
</style>
