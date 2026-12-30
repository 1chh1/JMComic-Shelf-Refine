<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { NAlert, NButton, NCheckbox, NModal, NRadioButton, NRadioGroup, NPagination, NSpin, NTag } from 'naive-ui'
import { useI18n } from '../i18n.ts'

interface Profile {
  uid: string
  name: string
  available: boolean
}
interface Detail {
  id: number
  title: string
  keeper: string | null
  targets: string[]
  last: boolean
}
interface Skip {
  id: number
  title: string
  reason: string
}
interface Preview {
  token: string
  ids: number[]
  count: number
  smart: boolean
  merge: boolean
  accounts: string[]
  unavailable: string[]
  external: string[]
  details: Detail[]
  skipped: Skip[]
}
const props = defineProps<{ uid: string; ids: number[]; smart: boolean; retry?: string; filtered: boolean }>()
const emit = defineEmits<{
  cancel: []
  ready: [retryToken: string]
  confirm: [plan: Preview]
}>()
const { t } = useI18n()
const profiles = ref<Profile[]>([])
const scope = ref<'all' | 'current' | 'selected'>('all')
const checked = ref<string[]>([])
const merge = ref(true)
const plan = ref<Preview>()
const accepted = ref(false)
const loading = ref(false)
const failure = ref('')
const page = ref(1)
const skipPage = ref(1)
const size = 30
const smart = computed(() => plan.value?.smart ?? props.smart)
const lastCount = computed(() => plan.value?.details.filter((d) => d.last).length ?? 0)
const targets = computed(() =>
  profiles.value.filter(
    (p) => scope.value === 'all' || (scope.value === 'current' ? p.uid === props.uid : checked.value.includes(p.uid)),
  ),
)
const allowed = computed(
  () => profiles.value.length > 0 && (smart.value ? profiles.value.length > 1 : targets.value.length > 0),
)
const shown = computed(() => plan.value?.details.slice((page.value - 1) * size, page.value * size))
const skipped = computed(() => plan.value?.skipped.slice((skipPage.value - 1) * size, skipPage.value * size))
function reorder(index: number, step: number) {
  const next = index + step
  if (next < 0 || next >= profiles.value.length) return
  const [item] = profiles.value.splice(index, 1)
  if (item) profiles.value.splice(next, 0, item)
}
function choose(uid: string, value: boolean) {
  checked.value = value ? [...new Set([...checked.value, uid])] : checked.value.filter((id) => id !== uid)
}
async function prepare() {
  if (loading.value || (!props.retry && !allowed.value)) return
  loading.value = true
  failure.value = ''
  accepted.value = false
  page.value = skipPage.value = 1
  try {
    const request = props.retry
      ? { kind: 'retry', token: props.retry }
      : props.smart
        ? { kind: 'duplicates', priority: profiles.value.map((p) => p.uid), merge: merge.value }
        : scope.value === 'current'
          ? { kind: 'current' }
          : { kind: scope.value, uids: targets.value.map((p) => p.uid) }
    const result = await invoke<Preview>('prepare_overview_removal', {
      accountUid: props.uid,
      ids: props.ids,
      scope: request,
    })
    plan.value = result
    emit('ready', props.retry ? result.token : '')
  } catch (e) {
    failure.value = String(e)
  } finally {
    loading.value = false
  }
}
onMounted(async () => {
  if (props.retry) return prepare()
  loading.value = true
  try {
    profiles.value = await invoke<Profile[]>('overview_removal_profiles')
    if (!profiles.value.some((p) => p.uid === props.uid)) {
      profiles.value = []
      failure.value = t('overview.stale')
    }
  } catch (e) {
    failure.value = String(e)
  } finally {
    loading.value = false
  }
})
function adjust() {
  plan.value = undefined
  accepted.value = false
}
function confirm() {
  if (accepted.value && plan.value?.count && !loading.value) emit('confirm', plan.value)
}
</script>

<template>
  <n-modal
    :show="true"
    preset="card"
    :title="t(smart ? 'cleanup.title' : 'overview.remove')"
    style="width: min(670px, 94vw); max-height: 92vh; overflow: auto"
    :mask-closable="false"
    :closable="!loading"
    :close-on-esc="!loading"
    @update:show="
      (v) => {
        if (!v) emit('cancel')
      }
    ">
    <div class="flex flex-col gap-3">
      <n-alert v-if="failure" type="error">{{ failure }}</n-alert>
      <n-spin v-if="loading" size="small" />
      <template v-else-if="!plan && !retry">
        <div>{{ t(filtered ? 'cleanup.filtered' : 'cleanup.chosen', { count: ids.length }) }}</div>
        <template v-if="smart">
          <n-alert type="info">{{ t('cleanup.policy') }}</n-alert>
          <strong>{{ t('cleanup.priority') }}</strong>
        </template>
        <template v-else>
          <n-radio-group v-model:value="scope" size="small">
            <n-radio-button v-for="kind in ['current', 'all', 'selected']" :key="kind" :value="kind">
              {{ t('cleanup.' + kind) }}
            </n-radio-button>
          </n-radio-group>
          <div class="text-xs opacity-75">{{ t('cleanup.scopeHint') }}</div>
        </template>
        <div class="accounts">
          <div
            v-for="(p, i) in profiles"
            :key="p.uid"
            class="account-row"
            :class="{ faded: !smart && scope === 'current' && p.uid !== uid }">
            <strong v-if="smart" class="number">{{ i + 1 }}</strong>
            <n-checkbox
              v-else
              :disabled="scope !== 'selected'"
              :checked="targets.some((item) => item.uid === p.uid)"
              :aria-label="p.name"
              @update:checked="(v) => choose(p.uid, v)" />
            <div class="flex-1 min-w-0">
              <div class="truncate">
                {{ p.name }}
                <span class="text-xs opacity-65">UID {{ p.uid }}</span>
              </div>
              <span v-if="!p.available" class="text-xs text-orange-600">{{ t('cleanup.offline') }}</span>
            </div>
            <n-tag v-if="p.uid === uid" size="small" :bordered="false">{{ t('cleanup.currentLabel') }}</n-tag>
            <template v-if="smart">
              <n-button size="tiny" :disabled="i === 0" :aria-label="t('cleanup.up') + p.name" @click="reorder(i, -1)">
                ↑
              </n-button>
              <n-button
                size="tiny"
                :disabled="i === profiles.length - 1"
                :aria-label="t('cleanup.down') + p.name"
                @click="reorder(i, 1)">
                ↓
              </n-button>
            </template>
          </div>
        </div>
        <n-checkbox v-if="smart" v-model:checked="merge">{{ t('cleanup.merge') }}</n-checkbox>
        <n-alert v-if="smart && !merge" type="warning">{{ t('cleanup.noMerge') }}</n-alert>
        <span v-if="smart && profiles.length < 2" class="text-orange-600">{{ t('cleanup.needTwo') }}</span>
      </template>
      <template v-if="plan">
        <n-alert v-if="plan.count" :type="smart ? 'info' : 'warning'">
          {{ t(smart ? 'cleanup.summary' : 'overview.removeWarning', { count: plan.ids.length, pairs: plan.count }) }}
          <div v-if="smart">{{ t(plan.merge ? 'cleanup.merge' : 'cleanup.noMerge') }}</div>
        </n-alert>
        <div v-else>{{ t('cleanup.nothing') }}</div>
        <div v-if="plan.accounts.length">{{ t('overview.targets') }} {{ plan.accounts.join('、') }}</div>
        <div v-if="plan.unavailable.length" class="text-orange-600">
          {{ t('overview.unavailable') }} {{ plan.unavailable.join('、') }}
        </div>
        <div v-if="plan.external.length">{{ t('overview.external') }} {{ plan.external.join('、') }}</div>
        <n-alert v-if="!smart && lastCount" type="warning">{{ t('cleanup.last', { count: lastCount }) }}</n-alert>
        <div v-if="plan.details.length" class="accounts">
          <div v-for="item in shown" :key="item.id" class="book">
            <div class="flex items-center gap-2">
              <strong class="truncate" :title="item.title">JM{{ item.id }}　{{ item.title }}</strong>
              <n-tag v-if="!smart && item.last" type="warning" size="small">{{ t('cleanup.lastLabel') }}</n-tag>
            </div>
            <div v-if="item.keeper" class="keep">{{ t('cleanup.keep') }}　{{ item.keeper }}</div>
            <div>{{ t('cleanup.drop') }}　{{ item.targets.join('、') }}</div>
          </div>
        </div>
        <n-pagination
          v-if="plan.details.length > size"
          v-model:page="page"
          :page-size="size"
          :item-count="plan.details.length"
          size="small" />
        <details v-if="plan.skipped.length">
          <summary class="cursor-pointer">{{ t('cleanup.skipped', { count: plan.skipped.length }) }}</summary>
          <div class="accounts text-xs">
            <div v-for="item in skipped" :key="item.id" class="book">
              JM{{ item.id }}　{{ item.title }} · {{ t('cleanup.' + item.reason) }}
            </div>
          </div>
          <n-pagination
            v-if="plan.skipped.length > size"
            v-model:page="skipPage"
            :page-size="size"
            :item-count="plan.skipped.length"
            size="small" />
        </details>
        <n-checkbox v-if="plan.count" v-model:checked="accepted">
          {{ t(smart ? 'cleanup.ack' : 'cleanup.ackManual') }}
        </n-checkbox>
      </template>
      <div class="flex flex-wrap justify-end gap-2">
        <n-button :disabled="loading" @click="emit('cancel')">{{ t('common.cancel') }}</n-button>
        <n-button v-if="plan && !retry" @click="adjust">
          {{ t('cleanup.back') }}
        </n-button>
        <n-button v-if="!plan && !retry" type="primary" :disabled="loading || !allowed" @click="prepare">
          {{ t(smart ? 'cleanup.preview' : 'cleanup.check') }}
        </n-button>
        <n-button v-if="plan?.count" type="error" :disabled="!accepted" @click="confirm">
          {{ t(smart ? 'cleanup.run' : 'overview.confirmRemove') }}
        </n-button>
      </div>
    </div>
  </n-modal>
</template>
<style scoped>
.accounts {
  max-height: 36vh;
  overflow: auto;
  border: 1px solid var(--shell-edge);
  background: var(--shell-side);
  border-radius: 11px;
}
.account-row,
.book {
  padding: 9px 12px;
  overflow-wrap: anywhere;
}
.account-row {
  display: flex;
  gap: 10px;
  align-items: center;
}
.account-row + .account-row,
.book + .book {
  border-top: 1px solid #8883;
}
.account-row:has([aria-checked=true]) { background: var(--shell-tint); }
.faded {
  opacity: 0.55;
}
.number {
  color: #d97706;
  min-width: 1.3em;
}
.keep {
  color: #168353;
}
:global(html[data-shelf-dark]) .keep {
  color: #5dd49a;
}
</style>
