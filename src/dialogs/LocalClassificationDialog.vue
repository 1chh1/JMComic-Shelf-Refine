<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NAlert, NButton, NInput, NModal, NSelect, NSpace } from 'naive-ui'
import { useI18n } from '../i18n.ts'
import { classificationScope } from '../localClassification.ts'

const { t } = useI18n()
const {
  accountUid,
  classification,
  comicToClassify,
  editClassification,
  loadClassification,
  checkFavorite,
  removedFavorites,
} = classificationScope.value
const selected = ref<string[]>([])
const newTags = ref<string[]>([])
const newTag = ref('')
const adding = ref(false)
const loading = ref(false)
const saving = ref(false)
const loaded = ref(false)
let favoriteRemoved = false
const error = ref('')

const options = computed(() =>
  [...(classification.value?.tags ?? []), ...newTags.value]
    .sort((a, b) => a.localeCompare(b))
    .map((tag) => ({ label: tag, value: tag })),
)

watch(
  comicToClassify,
  async (comic, _previous, onCleanup) => {
    if (comic === undefined) return
    let active = true
    onCleanup(() => {
      active = false
    })
    selected.value = []
    newTags.value = []
    newTag.value = ''
    adding.value = false
    loaded.value = false
    favoriteRemoved = false
    error.value = ''
    loading.value = true
    try {
      if (accountUid === null) {
        error.value = t('classification.needLogin')
        return
      }
      await checkFavorite(comic.id)
      await loadClassification()
      if (active && !favoriteRemoved) {
        selected.value = [...(classification.value?.comics.find((item) => item.id === comic.id)?.tags ?? [])]
        loaded.value = true
      }
    } catch (reason) {
      if (active) error.value = String(reason)
    } finally {
      if (active) loading.value = false
    }
  },
  { immediate: true },
)

watch(removedFavorites, (ids) => {
  const comic = comicToClassify.value
  if (comic !== undefined && ids.includes(comic.id)) {
    favoriteRemoved = true
    loaded.value = false
    error.value = t('classification.favoriteRequired')
  }
})

function addTag() {
  const proposed = newTag.value.trim()
  if (proposed === '') return
  const existing = options.value.find(({ value }) => value.toLowerCase() === proposed.toLowerCase())?.value
  const name = existing ?? proposed
  if (existing === undefined) newTags.value.push(name)
  if (!selected.value.includes(name)) selected.value.push(name)
  newTag.value = ''
  adding.value = false
}

function close() {
  if (!saving.value) comicToClassify.value = undefined
}

async function save() {
  const comic = comicToClassify.value
  if (comic === undefined || !loaded.value || saving.value) return
  saving.value = true
  error.value = ''
  try {
    await editClassification({
      kind: 'assign',
      comic,
      tags: selected.value,
      newTags: newTags.value.filter((tag) => selected.value.includes(tag)),
    })
    comicToClassify.value = undefined
  } catch (reason) {
    error.value = String(reason)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <n-modal
    :show="comicToClassify !== undefined"
    preset="card"
    :title="t('classification.editComic')"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="!saving"
    style="width: min(440px, calc(100vw - 32px))"
    @update:show="
      (value) => {
        if (!value) close()
      }
    ">
    <n-space vertical>
      <div class="break-words font-medium">{{ comicToClassify?.title }}</div>
      <n-alert v-if="error" type="error">{{ error }}</n-alert>
      <n-select
        v-model:value="selected"
        :options="options"
        :placeholder="t('classification.chooseTags')"
        :loading="loading"
        :disabled="!loaded || saving"
        multiple
        filterable
        clearable />
      <div v-if="adding && loaded" class="flex gap-2">
        <n-input
          v-model:value="newTag"
          :placeholder="t('classification.tagName')"
          :maxlength="40"
          autofocus
          @keydown.enter.prevent="addTag" />
        <n-button :disabled="newTag.trim() === ''" @click="addTag">{{ t('classification.add') }}</n-button>
      </div>
      <n-button v-else size="small" :disabled="!loaded || saving" @click="adding = true">
        {{ t('classification.newTag') }}
      </n-button>
    </n-space>
    <template #footer>
      <n-space justify="end">
        <n-button :disabled="saving" @click="close">{{ t('common.cancel') }}</n-button>
        <n-button type="primary" :loading="saving" :disabled="!loaded" @click="save">
          {{ t('classification.save') }}
        </n-button>
      </n-space>
    </template>
  </n-modal>
</template>
