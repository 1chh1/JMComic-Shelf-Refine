<script setup lang="ts">
import BrowseLayout from '../components/BrowseLayout.vue'
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { GetWeeklyInfoRespData, SearchResult, commands } from '../bindings.ts'
import { scrollListToTop } from '../listScroll.ts'
import { NPagination, NSelect, NTab, NTabs, SelectProps } from 'naive-ui'
import ComicCard from '../components/ComicCard.vue'
import { useGridColumns } from '../comicGrid.ts'
import LoadingSpinner from '../components/LoadingSpinner.vue'
import { useStore } from '../store.ts'
import { useI18n } from '../i18n.ts'
import { showError } from '../errors.ts'

const store = useStore()
const { t } = useI18n()

const currentView = ref<'ranking' | 'weekly'>('ranking')

/// 官方排行榜：总榜 / 月榜 / 周榜 / 日榜
const rankingOrders = [
  { value: 'mr', label: t('ranking.recent') },
  { value: 'mv', label: t('ranking.total') },
  { value: 'mv_m', label: t('ranking.month') },
  { value: 'mv_w', label: t('ranking.week') },
  { value: 'mv_t', label: t('ranking.day') },
]
const rankingCategories = [
  { value: '0', label: t('ranking.all') },
  { value: 'doujin', label: t('ranking.doujin') },
  { value: 'single', label: t('ranking.single') },
  { value: 'short', label: t('ranking.short') },
  { value: 'another', label: t('ranking.other') },
  { value: 'hanman', label: t('ranking.hanman') },
]
/// 排行榜接口每页固定 80 条
const RANKING_PAGE_SIZE = 80

const rankingOrder = ref('mv_w')
const rankingCategory = ref('0')
const rankingPage = ref(1)
const listRef = ref<HTMLElement>()
/// 网格列数跟着窗口宽度走；排行榜和每周必看是两个容器，各看各的
const gridStyle = useGridColumns(listRef, () => store.gridItemWidth)
const weeklyListRef = ref<HTMLElement>()
const weeklyGridStyle = useGridColumns(weeklyListRef, () => store.gridItemWidth)
const rankingResult = ref<SearchResult>()

const rankingPageCount = computed(() =>
  rankingResult.value === undefined ? 1 : Math.max(1, Math.ceil(rankingResult.value.total / RANKING_PAGE_SIZE)),
)

const rankingLoading = ref<boolean>(false)
const weeklyLoading = ref<boolean>(false)
const loading = computed(() =>
  currentView.value === 'ranking' ? rankingLoading.value : weeklyLoading.value,
)

/// 连点榜种/周期/翻页时只认最后一次请求：旧响应晚到不许覆盖新结果
let rankingRequestId = 0

async function getRanking() {
  const current = ++rankingRequestId
  rankingLoading.value = true
  try {
    const result = await commands.getRanking(rankingCategory.value, rankingOrder.value, rankingPage.value)
    if (current !== rankingRequestId) {
      return
    }
    if (result.status === 'error') {
      showError(result.error)
      return false
    }
    rankingResult.value = result.data
    return true
  } finally {
    if (current === rankingRequestId) {
      rankingLoading.value = false
    }
  }
}

/// 换榜种/周期/页码：先把列表滚回顶部，失败时保留旧数据（别让整块变成空白）
async function reloadRanking() {
  await getRanking()
  await nextTick()
  scrollListToTop(listRef.value)
}

watch([rankingCategory, rankingOrder], async () => {
  // 页码回到第 1 页时由下面的 watcher 请求，避免同一个查询发两次
  if (rankingPage.value !== 1) {
    rankingPage.value = 1
    return
  }
  await reloadRanking()
})

watch(rankingPage, reloadRanking)

const weeklyInfo = ref<GetWeeklyInfoRespData>()

const selectedCategoryId = ref<string>('')
const currentWeeklyTypeId = ref<string>('')

const categoryOptions = computed<SelectProps['options']>(() =>
  weeklyInfo.value?.categories.map((category) => ({
    label: category.time,
    value: category.id,
  })),
)

let weeklyLoad: ReturnType<typeof getWeekly> | undefined
watch(
  () => [selectedCategoryId.value, currentWeeklyTypeId.value],
  () => {
    weeklyLoad = getWeekly()
  },
)

let weeklyRequestId = 0

async function getWeekly() {
  const current = ++weeklyRequestId
  weeklyLoading.value = true
  try {
    const result = await commands.getWeekly(selectedCategoryId.value, currentWeeklyTypeId.value)
    if (current !== weeklyRequestId) {
      return
    }
    if (result.status === 'error') {
      showError(result.error)
      return false
    }
    store.getWeeklyResult = result.data
    return true
  } finally {
    if (current === weeklyRequestId) {
      weeklyLoading.value = false
    }
  }
}

let infoRequest = 0
async function refreshWeekly() {
  const ticket = ++infoRequest

  const result = await commands.getWeeklyInfo()
  if (ticket !== infoRequest) return
  if (result.status === 'error') {
    showError(result.error)
    return false
  }

  // 线路可能返回空结果。保留上次成功的分类和内容，允许 F5 重试。
  if (!Array.isArray(result.data?.categories) || !Array.isArray(result.data?.type)) return false
  const firstCategory = result.data.categories[0]
  const lastType = result.data.type[result.data.type.length - 1]
  if (firstCategory != null && lastType != null) {
    weeklyInfo.value = result.data
    const category = result.data.categories.find(item => item.id === selectedCategoryId.value) ?? firstCategory
    const type = result.data.type.find(item => item.id === currentWeeklyTypeId.value) ?? lastType
    if (category.id === selectedCategoryId.value && type.id === currentWeeklyTypeId.value) return getWeekly()
    selectedCategoryId.value = category.id
    currentWeeklyTypeId.value = type.id
    await nextTick()
    return weeklyLoad
  }
  return false
}
onMounted(() => { void getRanking(); void refreshWeekly() })
defineExpose({ getRanking, refreshWeekly })
</script>

<template>
  <div class="browse-page h-full flex flex-col">
    <div class="browse-tools flex flex-wrap items-center gap-2 box-border px-2 pt-2 shrink-0">
      <n-tabs class="w-auto" type="line" size="small" v-model:value="currentView">
        <n-tab name="ranking">{{ t('ranking.tabRanking') }}</n-tab>
        <n-tab name="weekly">{{ t('ranking.tabWeekly') }}</n-tab>
      </n-tabs>

      <template v-if="currentView === 'ranking'">
        <n-tabs class="w-auto" type="line" size="small" v-model:value="rankingOrder">
          <n-tab v-for="order in rankingOrders" :key="order.value" :name="order.value">{{ order.label }}</n-tab>
        </n-tabs>
        <n-select
          class="w-24"
          v-model:value="rankingCategory"
          :options="rankingCategories"
          :show-checkmark="false"
          size="small" />
      </template>

      <template v-else-if="weeklyInfo !== undefined">
        <n-select
          class="w-52"
          v-if="categoryOptions !== undefined"
          v-model:value="selectedCategoryId"
          :options="categoryOptions"
          :show-checkmark="false"
          size="small" />
        <n-tabs class="w-auto" type="line" size="small" v-model:value="currentWeeklyTypeId">
          <n-tab v-for="weeklyType in weeklyInfo.type" :key="weeklyType.id" :name="weeklyType.id">
            {{ weeklyType.title }}
          </n-tab>
        </n-tabs>
      </template>
      <BrowseLayout />
    </div>

    <div v-if="loading" class="flex flex-col items-center gap-3 py-16 text-orange">
      <loading-spinner :size="14" />
      <span class="text-sm text-gray-500">{{ t('ranking.loading') }}</span>
    </div>

    <div
      ref="listRef"
      v-if="!loading && currentView === 'ranking' && rankingResult !== undefined"
      class="overflow-auto box-border px-2 pt-2"
      :class="store.comicLayout === 'list' ? 'flex flex-col gap-row-2' : 'browse-grid grid gap-2 content-start'"
      :style="store.comicLayout === 'grid' ? gridStyle : undefined">
      <ComicCard
        v-for="comicInRanking in rankingResult.content"
        :key="comicInRanking.id"
        :layout="store.comicLayout"
        :comic-id="comicInRanking.id"
        :comic-title="comicInRanking.name"
        :comic-author="comicInRanking.author"
        :comic-category="comicInRanking.category"
        :comic-category-sub="comicInRanking.categorySub"
        :comic-downloaded="comicInRanking.isDownloaded"
        :comic-download-dir="comicInRanking.comicDownloadDir"
        :is-favorite="comicInRanking.isFavorite" />
    </div>

    <div
      v-if="currentView === 'ranking' && rankingResult !== undefined && rankingPageCount > 0"
      class="flex items-center justify-center gap-3 box-border p-2 pt-0 mt-auto">
      <span class="text-xs text-gray-500">
        {{ t('ranking.totalCount', { count: rankingResult?.total ?? 0 }) }}
      </span>
      <n-pagination
        :page-count="rankingPageCount"
        :page="rankingPage"
        @update:page="rankingPage = $event" />
    </div>

    <div
      ref="weeklyListRef"
      v-if="!loading && currentView === 'weekly' && store.getWeeklyResult !== undefined"
      class="overflow-auto box-border px-2 pt-2"
      :class="store.comicLayout === 'list' ? 'flex flex-col gap-row-2' : 'browse-grid grid gap-2 content-start'"
      :style="store.comicLayout === 'grid' ? weeklyGridStyle : undefined">
      <ComicCard
        v-for="comicInWeekly in store.getWeeklyResult.list"
        :key="comicInWeekly.id"
        :layout="store.comicLayout"
        :comic-id="comicInWeekly.id"
        :comic-title="comicInWeekly.name"
        :comic-author="comicInWeekly.author"
        :comic-category="comicInWeekly.category"
        :comic-category-sub="comicInWeekly.category_sub"
        :comic-downloaded="comicInWeekly.is_downloaded"
        :comic-download-dir="comicInWeekly.comic_download_dir"
        :is-favorite="comicInWeekly.is_favorite" />
    </div>
  </div>
</template>
