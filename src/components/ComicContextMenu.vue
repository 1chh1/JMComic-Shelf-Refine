<script setup lang="ts">
import { computed, h, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { NDropdown, useMessage, type DropdownOption } from 'naive-ui'
import { PhBookOpen, PhCopy, PhDownloadSimple, PhFileZip, PhFolderOpen, PhStar, PhTag, PhUsers, PhCloudArrowDown, PhPencilSimple, PhClock } from '@phosphor-icons/vue'
import { useStore } from '../store.ts'
import { useI18n } from '../i18n.ts'
import { openComicDetail } from '../openComicDetail.ts'
import { openClassificationEditor } from '../localClassification.ts'
import { contextTarget as target, useComicActions } from './comicActions.ts'
import { useBookmark } from '../bookmarks.ts'
import FavoriteButton from './FavoriteButton.vue'

const store = useStore()
const { t } = useI18n()
const message = useMessage()
const actions = useComicActions()
const favorite = ref<InstanceType<typeof FavoriteButton>>()
const visible = ref(false)
const { state } = useBookmark(() => target.value?.id ?? 0, () => !!target.value?.favorite)
const colors = { orange: '#f58a21', blue: '#3994f5', purple: '#a06ae8' }
watch(target, next => { visible.value = !!next }, { flush: 'sync' })
function close() { visible.value = false }
watch([() => store.userProfile?.uid, () => store.currentTabName], () => {
  close()
  target.value = undefined
})
function escape(e: KeyboardEvent) { if (e.key === 'Escape') close() }
onMounted(() => {
  window.addEventListener('blur', close)
  window.addEventListener('keydown', escape)
})
onBeforeUnmount(() => {
  window.removeEventListener('blur', close)
  window.removeEventListener('keydown', escape)
})
const options = computed<DropdownOption[]>(() => {
  const item = target.value
  if (!item) return []
  const disabled = !!(favorite.value?.acting || favorite.value?.syncing)
  const { current, color, hint } = state.value
  const icon = (component: typeof PhStar) => () => h(component, { size: 17 })
  const rows: DropdownOption[] = [
    { key: 'detail', label: t('marks.detail') + ' · JM' + item.id, icon: icon(PhBookOpen) },
    { key: 'read', label: t('comic.read'), icon: icon(PhBookOpen) },
    { type: 'divider', key: 'before-favorite' },
    {
      key: current ? 'remove' : 'add', disabled,
      label: () => h('span', { class: 'context-favorite', title: hint, style: current ? { color: '#e98421', fontWeight: '600' } : {} },
        t(current ? 'marks.remove' : 'favoriteButton.addToAll')),
      icon: () => h(PhStar, { size: 18, weight: current ? 'fill' : 'regular', color: current ? '#f58a21' : undefined }),
    },
    { key: 'cross', disabled, icon: icon(PhUsers), label: () => h('span', { title: hint }, [
      t('cross.title'), color ? h('span', { style: { color: colors[color], marginLeft: '10px', fontSize: '12px' } }, t('marks.' + color)) : null,
    ]) },
    { key: current ? 'sync-one' : 'add-sync', disabled, label: t(current ? 'singleSync.sync' : 'singleSync.add'), icon: icon(PhCloudArrowDown) },
    { key: 'temporary', label: t('shelf.add'), icon: icon(PhClock) },
    { key: 'tags', label: t('classification.editComic'), icon: icon(PhTag) },
  ]
  if (item.editNote) rows.push({ key: 'note', label: t('note.edit'), icon: icon(PhPencilSimple) })
  if (item.select) rows.push({ key: 'select', label: t(item.selected ? 'marks.unselect' : 'marks.select') })
  rows.push(
    { type: 'divider', key: 'before-files' },
    { key: 'download', label: t('comic.downloadAllChapters'), icon: icon(PhDownloadSimple) },
    { key: 'cbz', label: t('marks.cbz'), icon: icon(PhFileZip) },
  )
  if (item.directory) rows.push({ key: 'dir', label: t('comic.openDownloadDir'), icon: icon(PhFolderOpen) })
  rows.push({ key: 'copy', label: t('marks.copy'), icon: icon(PhCopy), children: [
    { key: 'copy-id', label: t('marks.id') }, { key: 'copy-title', label: t('marks.title') },
  ] })
  return rows
})
async function select(key: string) {
  const item = target.value
  if (!item || !visible.value) return
  close()
  switch (key) {
    case 'detail': return item.local ? store.pickComic(item.local) : openComicDetail(item.id)
    case 'read': return store.openReader(item.local ? { comic: item.local } : { comicId: item.id })
    case 'tags': return openClassificationEditor(item.id, item.title, item.author)
    case 'download': return actions.download(item.id)
    case 'cbz': return actions.exportCbz(item.id)
    case 'dir': return item.directory && actions.openDir(item.directory)
    case 'note': return item.editNote?.()
    case 'select': return item.select?.()
    case 'copy-id':
    case 'copy-title':
      try {
        await navigator.clipboard.writeText(key === 'copy-id' ? String(item.id) : item.title)
        message.success(t('marks.copied'))
      } catch { message.error(t('marks.copyFailed')) }
      return
    default: return favorite.value?.onFavoriteSelect(key)
  }
}
</script>

<template>
  <template v-if="target">
    <FavoriteButton ref="favorite" actions-only :key="target.id" :comic-id="target.id"
      :comic-title="target.title" :comic-author="target.author" :is-favorite="target.favorite"
      :overview-folder="target.folder" />
    <n-dropdown trigger="manual" :show="visible" :x="target.x" :y="target.y" :options="options"
      placement="bottom-start" :show-arrow="false" :on-clickoutside="close" @select="select" />
  </template>
</template>
