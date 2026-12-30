<script setup lang="ts">
import { PhMagnifyingGlass } from '@phosphor-icons/vue'
import LocalBooks from '../components/LocalBooks.vue'
import BrowseLayout from '../components/BrowseLayout.vue'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { NAlert, NButton, NEmpty, NInput, NModal, NSpace, NSpin, NPagination, useDialog } from 'naive-ui'
import { useI18n } from '../i18n.ts'
import { classificationScope, openClassificationEditor } from '../localClassification.ts'
import { useStore } from '../store.ts'

const { t } = useI18n()
const store = useStore()
const dialog = useDialog()
const { accountUid, classification, editClassification, loadClassification, syncFavorites } = classificationScope.value
let deleteConfirmation: ReturnType<typeof dialog.warning> | undefined
const activeTag = ref<string>()
const tagEditor = ref(false)
const renameFrom = ref<string>()
const name = ref('')
const loading = ref(false)
const saving = ref(false)
const error = ref('')
const editError = ref('')

const allComics = computed(() => classification.value?.comics ?? [])
const query = ref('')
const page = ref(1)
const results = ref<HTMLElement>()
const shownComics = computed(() => {
  const q = query.value.trim().toLowerCase()
  return allComics.value.filter(comic =>
    (!activeTag.value || comic.tags.includes(activeTag.value)) &&
    (!q || [comic.title, comic.author, 'JM' + comic.id, ...comic.tags].join(' ').toLowerCase().includes(q)))
})
const pageBooks = computed(() => shownComics.value.slice((page.value - 1) * 40, page.value * 40)
  .map(comic => ({ ...comic, name: comic.title })))
watch([activeTag, query], () => { page.value = 1; results.value?.scrollTo(0, 0) })
watch(page, () => results.value?.scrollTo(0, 0))
watch(shownComics, rows => { page.value = Math.min(page.value, Math.max(1, Math.ceil(rows.length / 40))) })
const tags = computed(() => {
  const counts = new Map<string, number>()
  for (const comic of allComics.value) {
    for (const tag of comic.tags) counts.set(tag, (counts.get(tag) ?? 0) + 1)
  }
  return [...(classification.value?.tags ?? [])]
    .sort((a, b) => a.localeCompare(b))
    .map((tag) => ({ name: tag, count: counts.get(tag) ?? 0 }))
})

watch(classification, (value) => {
  if (activeTag.value !== undefined && !value?.tags.includes(activeTag.value)) activeTag.value = undefined
})

async function load() {
  if (accountUid === null) return
  loading.value = true
  error.value = ''
  try {
    await loadClassification()
    void syncFavorites()?.catch((error: unknown) => console.warn(error))
  } catch (reason) {
    error.value = String(reason)
  } finally {
    loading.value = false
  }
}

watch(
  () => store.currentTabName,
  (tab) => {
    if (tab === 'classification') void load()
  },
  { immediate: true },
)
onBeforeUnmount(() => deleteConfirmation?.destroy())

function editTag(from?: string) {
  renameFrom.value = from
  name.value = from ?? ''
  editError.value = ''
  tagEditor.value = true
}

async function saveTag() {
  const proposed = name.value.trim()
  if (saving.value || proposed === '') return
  const from = renameFrom.value
  const duplicate = tags.value.find((tag) => tag.name.toLowerCase() === proposed.toLowerCase() && tag.name !== from)
  if (duplicate !== undefined) {
    if (from === undefined) {
      activeTag.value = duplicate.name
      tagEditor.value = false
    } else {
      editError.value = t('classification.duplicate')
    }
    return
  }
  saving.value = true
  editError.value = ''
  try {
    await editClassification(
      from === undefined ? { kind: 'create', name: proposed } : { kind: 'rename', from, to: proposed },
    )
    activeTag.value = classification.value?.tags.find((tag) => tag.toLowerCase() === proposed.toLowerCase())
    tagEditor.value = false
  } catch (reason) {
    editError.value = String(reason)
  } finally {
    saving.value = false
  }
}

function confirmDelete() {
  const tag = activeTag.value
  if (tag === undefined) return
  deleteConfirmation = dialog.warning({
    title: t('classification.deleteTag'),
    content: t('classification.deleteConfirm', { name: tag }),
    positiveText: t('classification.delete'),
    negativeText: t('common.cancel'),
    onPositiveClick: async () => {
      try {
        await editClassification({ kind: 'delete', name: tag })
        return true
      } catch (reason) {
        error.value = String(reason)
        return false
      }
    },
  })
}
</script>

<template>
  <section class="local-classification p-3">
    <div class="mb-3 text-xs opacity-65">
      {{
        store.userProfile === undefined
          ? t('classification.guest')
          : t('classification.account', { name: store.userProfile.username })
      }}
    </div>
    <n-alert v-if="error" class="mb-3" type="error">
      {{ error }}
      <n-button class="ml-2" size="tiny" @click="load">{{ t('classification.retry') }}</n-button>
    </n-alert>
    <n-empty v-if="accountUid === null" class="py-9" :description="t('classification.needLogin')" />
    <n-spin v-else :show="loading">
      <div class="classification-body">
      <nav class="class-tags">
        <n-button size="small" secondary type="primary" :disabled="classification === undefined" @click="editTag()">
          + {{ t('classification.newTag') }}
        </n-button>
        <n-button size="small" :type="activeTag === undefined ? 'primary' : 'default'" @click="activeTag = undefined">
          {{ t('classification.all', { count: allComics.length }) }}
        </n-button>
        <n-button
          v-for="tag in tags"
          :key="tag.name"
          size="small"
          :type="activeTag === tag.name ? 'primary' : 'default'"
          @click="activeTag = tag.name">
          {{ tag.name }} · {{ tag.count }}
        </n-button>
      </nav>
      <div class="class-main">
      <div class="resource-tools">
        <n-input v-model:value="query" class="flex-1 min-w-30" size="small" clearable :placeholder="t('shelf.search')">
          <template #prefix><PhMagnifyingGlass /></template>
        </n-input>
        <BrowseLayout />
        <n-button v-if="activeTag !== undefined" size="small" @click="editTag(activeTag)">
          {{ t('classification.rename') }}
        </n-button>
        <n-button v-if="activeTag !== undefined" size="small" @click="confirmDelete">
          {{ t('classification.deleteTag') }}
        </n-button>
      </div>
      <div class="class-results" ref="results">
        <n-empty v-if="!loading && !error && !shownComics.length" class="py-9"
          :description="query ? t('shelf.none') : t(activeTag === undefined ? 'classification.empty' : 'classification.emptyTag')" />
        <LocalBooks :active="store.currentTabName === 'classification'" :books="pageBooks" @filter="activeTag = $event" v-slot="{ book }">
          <n-button size="tiny" :loading="store.isOpeningReader({ comicId: book.id })"
            @click="store.openReader({ comicId: book.id })">{{ t('comic.read') }}</n-button>
          <n-button size="tiny" @click="openClassificationEditor(book.id, book.name, book.author)">{{ t('classification.editComic') }}</n-button>
        </LocalBooks>
      </div>
      <n-pagination v-if="shownComics.length > 40" v-model:page="page" :item-count="shownComics.length" :page-size="40" :page-slot="5" />
      </div>
      </div>
    </n-spin>
    <n-modal
      v-model:show="tagEditor"
      preset="card"
      :title="t(renameFrom === undefined ? 'classification.newTag' : 'classification.rename')"
      :mask-closable="!saving"
      :close-on-esc="!saving"
      :closable="!saving"
      style="width: min(400px, calc(100vw - 32px))">
      <n-alert v-if="editError" class="mb-2" type="error">{{ editError }}</n-alert>
      <n-input
        v-model:value="name"
        :placeholder="t('classification.tagName')"
        :maxlength="40"
        @keydown.enter.prevent="saveTag" />
      <template #footer>
        <n-space justify="end">
          <n-button :disabled="saving" @click="tagEditor = false">{{ t('common.cancel') }}</n-button>
          <n-button type="primary" :loading="saving" :disabled="name.trim() === ''" @click="saveTag">
            {{ t('classification.save') }}
          </n-button>
        </n-space>
      </template>
    </n-modal>
  </section>
</template>

<style scoped>
.local-classification { display: flex; flex-direction: column; height: 100%; box-sizing: border-box; }
.local-classification :deep(.n-spin-container) { flex: 1; min-height: 0; }
.local-classification :deep(.n-spin-content) { height: 100%; }
.classification-body { height: 100%; display: flex; gap: 15px; }
.class-tags, .class-main { display: flex; flex-direction: column; gap: 7px; min-width: 0; }
.class-tags { width: clamp(148px, 16vw, 220px); flex: none; padding: 8px; border-radius: 12px; background: var(--shell-side); overflow: auto; }
.class-tags :deep(.n-button) { justify-content: flex-start; min-height: 32px; height: auto; padding: 7px 10px; border-radius: 8px; }
.class-tags :deep(.n-button__content) { white-space: normal; overflow-wrap: anywhere; text-align: left; line-height: 1.4; }
.class-main { flex: 1; }
.class-results { overflow: auto; flex: 1; }
@media(max-width: 820px) {
  .classification-body { flex-direction: column; gap: 6px; }
  .class-main { min-height: 0; }
  .class-tags { width: auto; flex-direction: row; flex-wrap: wrap; max-height: 120px; }
  .class-tags :deep(.n-button) { max-width: 100%; }
}
</style>
