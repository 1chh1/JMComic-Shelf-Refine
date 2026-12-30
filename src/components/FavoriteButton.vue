<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { recordBookmark, useBookmark } from '../bookmarks.ts'
import { showError } from '../errors.ts'
import { DropdownOption, NButton, NDropdown, NIcon, useMessage } from 'naive-ui'
import { commands } from '../bindings.ts'
import { favoriteFolders, refreshFavoriteFolders } from '../favoriteFolders.ts'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useStore } from '../store.ts'
import CrossFavoriteDialog from '../dialogs/CrossFavoriteDialog.vue'
import IconButton from './IconButton.vue'
import { PhStar } from '@phosphor-icons/vue'
import { useI18n } from '../i18n.ts'
import { shelf } from '../desktop/localShelf.ts'
import { useOverviewSync } from '../singleOverview.ts'

/// variant: 'icon' 用于漫画卡片，'button' 用于阅读器工具栏
const props = withDefaults(
  defineProps<{
    actionsOnly?: boolean
    overviewFolder?: import('../bindings.ts').FavoriteFolderRespData
    comicId: number
    comicTitle?: string
    comicAuthor?: string
    isFavorite?: boolean
    variant?: 'icon' | 'button'
  }>(),
  { isFavorite: false, variant: 'icon' },
)

const emit = defineEmits<{ favoriteChanged: [] }>()

const store = useStore()
const { t } = useI18n()
const message = useMessage()

const { syncing, syncOne } = useOverviewSync(() => props.comicId)
const crossId = ref<number>()
const { state, busy: acting, begin } = useBookmark(() => props.comicId, () => props.isFavorite)
const readerValue = ref<boolean>()
watch([() => props.comicId, () => props.isFavorite, () => store.userProfile?.uid], () => { readerValue.value = undefined })
watch([() => props.comicId, () => store.userProfile?.uid], () => { crossId.value = undefined })
const detachedReader = getCurrentWindow().label === 'reader'
const isFavoriteNow = computed(() => detachedReader ? readerValue.value ?? props.isFavorite : state.value.current)
function crossSaved(current: boolean, uid: string, name: string) {
  const id = crossId.value
  if (id === undefined) return
  const changed = current && props.comicId === id && !isFavoriteNow.value
  recordBookmark(uid, id, true, name)
  if (current && !store.userProfile) readerValue.value = true
  if (current) store.invalidateFavorites(uid)
  if (changed) emit('favoriteChanged')
  crossId.value = undefined
}

const starWeight = computed<'fill' | 'regular'>(() => (isFavoriteNow.value ? 'fill' : 'regular'))
const favoriteTitle = computed(() =>
  isFavoriteNow.value ? t('favoriteButton.titleFavorited') : t('favoriteButton.titleFavorite'),
)

const favoriteOptions = computed<DropdownOption[]>(() => {
  const options: DropdownOption[] = [
    isFavoriteNow.value
      ? { label: t('favoriteButton.remove'), key: 'remove' }
      : { label: t('favoriteButton.addToAll'), key: 'add' },
  ]

  options.push(isFavoriteNow.value
    ? { label: t('singleSync.sync'), key: 'sync-one' }
    : { label: t('singleSync.add'), key: 'add-sync' })
  options.push(
    { label: t('cross.title'), key: 'cross' },
    ...favoriteFolders.value.map((folder) => ({
      label: t('favoriteButton.addToFolder', { name: folder.name }),
      key: `folder:${folder.FID}`,
    })),
  )

  if (props.comicTitle !== undefined && props.comicId > 0) {
    options.push({ type: 'divider', key: 'divider' }, { label: t('shelf.add'), key: 'temporary' })
  }
  return options
})

/// 列表走共享缓存，后台刷新
function onFavoriteDropdownShow(show: boolean) {
  if (show && store.userProfile?.uid) {
    void refreshFavoriteFolders()
  }
}

async function onFavoriteSelect(key: string) {
  if (acting.value || syncing.value) return
  if (key === 'cross') { crossId.value = props.comicId; return }
  const finish = begin()
  try {
    if (key === 'sync-one' || key === 'add-sync') {
      const previous = isFavoriteNow.value
      const outcome = key === 'sync-one' ? await syncOne('sync', props.overviewFolder) : await syncOne('add')
      if (outcome && outcome !== 'notFavorite') {
        if (!store.userProfile) readerValue.value = true
        if (!previous) emit('favoriteChanged')
      }
      return
    }
    await runFavoriteAction(key)
  } finally { finish() }
}

async function runFavoriteAction(key: string) {
  if (key === 'temporary') {
    try {
      await shelf.add({ id: props.comicId, name: props.comicTitle ?? '', author: props.comicAuthor ?? '' })
      message.success(t('shelf.added'))
    } catch (error) {
      message.error(String(error))
    }
    return
  }
  const comicId = props.comicId
  const accountUid = store.userProfile?.uid
  if (accountUid === undefined) {
    message.warning(t('favoriteButton.needLogin'))
    return
  }

  if (key === 'add' || key === 'remove') {
    const result = await commands.toggleFavorite(comicId, key === 'add', accountUid)
    if (result.status === 'error') {
      console.error(result.error)
      showError(result.error)
      return
    }
    if (store.userProfile?.uid !== accountUid) return
    recordBookmark(accountUid, comicId, result.data, store.userProfile.username)
    store.invalidateFavorites(accountUid, result.data ? undefined : comicId)
    message.success(result.data ? t('favoriteButton.addedToAll') : t('favoriteButton.removed'))
    emit('favoriteChanged')
    return
  }

  if (key.startsWith('folder:')) {
    const folderId = key.slice('folder:'.length)

    const adding = !isFavoriteNow.value
    if (adding) {
      const favoriteResult = await commands.toggleFavorite(comicId, true, accountUid)
      if (favoriteResult.status === 'error') {
        console.error(favoriteResult.error)
        showError(favoriteResult.error)
        return
      }
      if (store.userProfile?.uid !== accountUid) return
      recordBookmark(accountUid, comicId, favoriteResult.data, store.userProfile.username)
      if (!favoriteResult.data) return
    }

    const moveResult = await commands.moveFavoriteToFolder(comicId, folderId)
    if (store.userProfile?.uid !== accountUid) return
    if (adding || moveResult.status === 'ok') store.invalidateFavorites(accountUid)
    if (moveResult.status === 'error') {
      console.error(moveResult.error)
      showError(moveResult.error)
      return
    }

    const folder = favoriteFolders.value.find((item) => item.FID === folderId)
    message.success(t('favoriteButton.added', { name: folder?.name ?? folderId }))
    emit('favoriteChanged')
  }
}
defineExpose({ onFavoriteSelect, acting, syncing })
</script>

<template>
  <n-dropdown
    v-if="!actionsOnly"
    trigger="click"
    :options="favoriteOptions"
    :disabled="acting || syncing"
    :show-arrow="false"
    @select="onFavoriteSelect"
    @update:show="onFavoriteDropdownShow">
    <span>
      <IconButton v-if="variant === 'icon'" :title="favoriteTitle" :disabled="acting || syncing" :aria-busy="acting || syncing">
        <PhStar :size="20" :weight="starWeight" :class="isFavoriteNow ? 'text-yellow-5' : ''" />
      </IconButton>
      <n-button v-else size="small" :title="favoriteTitle" :loading="acting || syncing">
        <template #icon>
          <n-icon size="18">
            <PhStar :weight="starWeight" :color="isFavoriteNow ? '#f59e0b' : undefined" />
          </n-icon>
        </template>
      </n-button>
    </span>
  </n-dropdown>
  <CrossFavoriteDialog v-if="crossId" :comic-id="crossId" :title="comicTitle"
    @close="crossId = undefined" @saved="crossSaved" />
</template>
