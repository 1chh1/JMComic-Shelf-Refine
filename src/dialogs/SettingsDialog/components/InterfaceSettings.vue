<script setup lang="ts">
import { COVER_PREVIEW_SCALE_MAX, COVER_PREVIEW_SCALE_MIN, useStore } from '../../../store.ts'
import { useSoutubot } from '../../../search/soutubot'
import { NButton, NRadio, NRadioGroup, NSlider, NSwitch, useDialog } from 'naive-ui'
import { localeOptions, setLocale, useI18n, type Locale } from '../../../i18n.ts'
import { hideRareTags, setHideRareTags } from '../../../hideRareTags.ts'
import { historySource, setHistorySource, type HistorySource } from '../../../historySource.ts'
import { Language } from '../../../bindings.ts'
import { LOCAL_HISTORY_LIMITS, listLocalHistory, localHistoryLimit, setLocalHistoryLimit } from '../../../reader/history.ts'

const store = useStore()
const { t } = useI18n()
const dialog = useDialog()
const launchSoutu = useSoutubot()

function onFavoriteColumnsChange(value: string | number) {
  if (value === 'auto' || value === 8 || value === 5) store.setFavoriteGridColumns(value)
}

function onFavoriteListScaleChange(value: string | number) {
  if (value === 1 || value === 1.5 || value === 2) store.setFavoriteListScale(value)
}

function onHistorySourceChange(value: HistorySource) {
  if (value !== 'local' || historySource.value === 'local') {
    setHistorySource(value)
    return
  }
  dialog.warning({
    title: t('settings.historyLocalWarningTitle'),
    content: () => t('settings.historyLocalWarningContent'),
    positiveText: t('common.confirm'),
    negativeText: t('common.cancel'),
    onPositiveClick: () => setHistorySource('local'),
  })
}

function changeHistoryLimit(value: string | number) {
  const limit = Number(value)
  const removed = listLocalHistory().length - limit
  if (removed <= 0) {
    setLocalHistoryLimit(limit)
    return
  }
  dialog.warning({
    title: t('settings.historyLimit'),
    content: t('settings.historyTrim', { count: removed, limit }),
    positiveText: t('common.confirm'),
    negativeText: t('common.cancel'),
    onPositiveClick: () => setLocalHistoryLimit(limit),
  })
}

function onLanguageChange(value: string | number) {
  if (store.config === undefined) {
    return
  }
  store.config.language = value as Language
  setLocale(value as Locale)
}

function onLayoutChange(value: string | number) {
  if (value === 'list' || value === 'grid') {
    store.setComicLayout(value)
  }
}

function onGridSizeChange(value: string | number) {
  if (value === 'small' || value === 'medium' || value === 'large') {
    store.setGridSize(value)
  }
}

function onCoverPreviewChange(value: boolean) {
  store.setCoverPreview(value)
}

function onSplitReaderChange(value: boolean) {
  if (store.config !== undefined) {
    store.config.splitReader = value
  }
}

function onScaleChange(value: number) {
  store.setCoverPreviewScale(value)
}
</script>

<template>
  <div class="flex flex-col">
    <div class="flex flex-col mt-2">
      <span class="font-bold">{{ t('settings.language') }}</span>
      <n-radio-group :value="store.config?.language" @update:value="onLanguageChange">
        <n-radio v-for="option in localeOptions" :key="option.value" :value="option.value">
          {{ option.label }}
        </n-radio>
      </n-radio-group>
    </div>

    <div class="flex items-center gap-2 mt-4">
      <span class="font-bold">{{ t('interface.darkMode') }}</span>
      <n-switch
        :aria-label="t('interface.darkMode')"
        :value="store.darkMode"
        @update:value="store.setDarkMode" />
    </div>
    <div class="flex items-center flex-wrap gap-2 mt-4">
      <span class="font-bold">{{ t('soutu.title') }}</span>
      <n-button size="tiny" quaternary @click="launchSoutu(true)">{{ t('soutu.browser') }} ↗</n-button>
    </div>

    <div class="flex flex-col mt-4">
      <span class="font-bold">{{ t('interface.layout') }}</span>
      <n-radio-group :value="store.comicLayout" @update:value="onLayoutChange">
        <n-radio value="list">{{ t('interface.layoutList') }}</n-radio>
        <n-radio value="grid">{{ t('interface.layoutGrid') }}</n-radio>
      </n-radio-group>
    </div>

    <div class="flex flex-col mt-2">
      <span class="font-bold">{{ t('interface.gridSize') }}</span>
      <n-radio-group
        :value="store.gridSize"
        :disabled="store.comicLayout !== 'grid'"
        @update:value="onGridSizeChange">
        <n-radio value="small">{{ t('interface.gridSmall') }}</n-radio>
        <n-radio value="medium">{{ t('interface.gridMedium') }}</n-radio>
        <n-radio value="large">{{ t('interface.gridLarge') }}</n-radio>
      </n-radio-group>
    </div>

    <div class="flex flex-col mt-3">
      <span class="font-bold">{{ t('interface.favoriteGridColumns') }}</span>
      <n-radio-group :value="store.favoriteGridColumns" @update:value="onFavoriteColumnsChange">
        <n-radio value="auto">{{ t('interface.favoriteGridAuto') }}</n-radio>
        <n-radio :value="8">{{ t('interface.favoriteGridPerRow', { count: 8 }) }}</n-radio>
        <n-radio :value="5">{{ t('interface.favoriteGridPerRow', { count: 5 }) }}</n-radio>
      </n-radio-group>
    </div>

    <div class="flex flex-col mt-3">
      <span class="font-bold">{{ t('interface.favoriteListScale') }}</span>
      <n-radio-group :value="store.favoriteListScale" @update:value="onFavoriteListScaleChange">
        <n-radio :value="1">{{ t('interface.favoriteListNormal') }}</n-radio>
        <n-radio :value="1.5">{{ t('interface.times', { value: 1.5 }) }}</n-radio>
        <n-radio :value="2">{{ t('interface.times', { value: 2 }) }}</n-radio>
      </n-radio-group>
    </div>

    <div class="flex items-center gap-2 mt-3">
      <span class="font-bold">{{ t('interface.hideRareTags') }}</span>
      <n-switch :value="hideRareTags" @update:value="setHideRareTags" />
    </div>

    <div class="flex flex-col mt-3">
      <span class="font-bold">{{ t('settings.historySource') }}</span>
      <n-radio-group :value="historySource" @update:value="onHistorySourceChange">
        <n-radio value="official">{{ t('settings.historyOfficial') }}</n-radio>
        <n-radio value="local">{{ t('settings.historyLocal') }}</n-radio>
      </n-radio-group>
    </div>

    <div class="flex flex-col mt-3">
      <span class="font-bold">{{ t('settings.historyLimit') }}</span>
      <n-radio-group :value="localHistoryLimit" @update:value="changeHistoryLimit">
        <n-radio v-for="limit in LOCAL_HISTORY_LIMITS" :key="limit" :value="limit">{{ limit }}</n-radio>
      </n-radio-group>
    </div>

    <div class="flex items-center gap-2 mt-5">
      <span class="font-bold">{{ t('interface.splitReader') }}</span>
      <n-switch :value="store.config?.splitReader ?? false" @update:value="onSplitReaderChange" />
    </div>

    <div class="flex items-center gap-2 mt-3">
      <span class="font-bold">{{ t('interface.coverPreview') }}</span>
      <!-- 悬停预览只作用于列表模式 -->
      <n-switch
        :value="store.coverPreview"
        :disabled="store.comicLayout === 'grid'"
        @update:value="onCoverPreviewChange" />
    </div>

    <div class="flex items-center mt-3">
      <span class="font-bold shrink-0">{{ t('interface.previewScale') }}</span>
      <n-slider
        class="flex-1 mx-3"
        :min="COVER_PREVIEW_SCALE_MIN"
        :max="COVER_PREVIEW_SCALE_MAX"
        :step="0.1"
        :disabled="store.comicLayout === 'grid' || !store.coverPreview"
        :value="store.coverPreviewScale"
        @update:value="onScaleChange" />
      <span class="shrink-0">{{ t('interface.times', { value: store.coverPreviewScale.toFixed(1) }) }}</span>
    </div>
  </div>
</template>
