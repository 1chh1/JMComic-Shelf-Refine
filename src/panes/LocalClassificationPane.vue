<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { NAlert, NButton, NEmpty, NInput, NModal, NSpace, NSpin, NTag, useDialog } from 'naive-ui'
import { useI18n } from '../i18n.ts'
import { classificationScope, openClassificationEditor } from '../localClassification.ts'
import { openComicDetail } from '../openComicDetail.ts'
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
const shownComics = computed(() => {
  const filter = activeTag.value
  return allComics.value.filter((comic) => filter === undefined || comic.tags.includes(filter))
})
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
  <section class="mx-auto max-w-4xl p-3">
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
      <div class="flex flex-wrap items-center gap-2 mb-3">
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
      </div>
      <div class="flex flex-wrap gap-2 mb-4">
        <n-button size="small" secondary :disabled="classification === undefined" @click="editTag()">
          {{ t('classification.newTag') }}
        </n-button>
        <n-button v-if="activeTag !== undefined" size="small" @click="editTag(activeTag)">
          {{ t('classification.rename') }}
        </n-button>
        <n-button v-if="activeTag !== undefined" size="small" @click="confirmDelete">
          {{ t('classification.deleteTag') }}
        </n-button>
      </div>
      <n-empty
        v-if="!loading && !error && shownComics.length === 0"
        class="py-9"
        :description="t(activeTag === undefined ? 'classification.empty' : 'classification.emptyTag')" />
      <ul v-else class="m-0 p-0 list-none flex flex-col gap-2">
        <li v-for="comic in shownComics" :key="comic.id" class="border border-solid border-current/15 rounded-md p-3">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <button
                type="button"
                class="text-left bg-transparent border-none p-0 font-semibold text-inherit cursor-pointer break-words hover:text-blue-5"
                @click="openComicDetail(comic.id)">
                {{ comic.title || `JM${comic.id}` }}
              </button>
              <div class="mt-1 text-xs opacity-65">
                JM{{ comic.id }}
                <span v-if="comic.author">· {{ comic.author }}</span>
              </div>
            </div>
            <div class="flex gap-1 shrink-0">
              <n-button
                size="tiny"
                :loading="store.isOpeningReader({ comicId: comic.id })"
                @click="store.openReader({ comicId: comic.id })">
                {{ t('comic.read') }}
              </n-button>
              <n-button size="tiny" @click="openClassificationEditor(comic.id, comic.title, comic.author)">
                {{ t('classification.editComic') }}
              </n-button>
            </div>
          </div>
          <div class="mt-2 flex flex-wrap gap-1">
            <n-tag v-for="tag in comic.tags" :key="tag" size="small" :bordered="false">{{ tag }}</n-tag>
          </div>
        </li>
      </ul>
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
