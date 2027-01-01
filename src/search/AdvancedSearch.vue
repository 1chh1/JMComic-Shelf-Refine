<script setup lang="ts">
import { t } from '../i18n'
import { computed, ref, watch } from 'vue'
import { useStore } from '../store'
import { compose, count, planSearch } from './advanced'
import { damaged, fold, groups, library, save, selectable, unique } from './tagLibrary'
import TagTransfer from './TagTransfer.vue'

const props = defineProps<{ initial: string; ignored: boolean }>()
const emit = defineEmits<{ run: [raw: string, ignore: boolean] }>()
const store = useStore()
const official = computed(() => groups(store.categoryResp?.blocks))
const all = computed(() => unique([...official.value.flatMap((g) => g.content), ...library.value.tags]))
const words = props.initial.trim().split(/\s+/)
const plain = words.filter((t) => !/^[-+]./.test(t))
const include = ref(words.filter((t) => /^\+./.test(t)).map((t) => t.slice(1)))
const exclude = ref(words.filter((t) => /^-./.test(t)).map((t) => t.slice(1)))
if (plain.length === 1 && plain[0] && all.value.some((t) => fold(t) === fold(plain[0])))
  include.value.unshift(plain.shift()!)
const keyword = ref(include.value.length || exclude.value.length ? plain.join(' ') : props.initial.trim())
const ignore = ref(props.ignored)
const blocked = computed(() => library.value.blocked)
const used = computed(() => count(blocked.value.map((t) => ' -' + t).join('')))
const selected = computed(() => [include.value, exclude.value, blocked.value])
const labels = [t('advanced.include'), t('advanced.exclude'), t('advanced.permanent')]
const signs = ['＋', '−', '⊘']
const mode = ref(0)
const tab = ref(0)
const filter = ref('')
const notice = ref('')
const limit = ref(100)
watch([tab, filter], () => (limit.value = 100))
const raw = computed(() => compose(keyword.value, include.value, exclude.value))
const plan = computed(() => planSearch(raw.value, blocked.value, ignore.value))
const filtered = computed(() => {
  const source =
    filter.value.trim() || tab.value === 1
      ? all.value
      : tab.value === 2
        ? library.value.recent
        : tab.value === 3
          ? blocked.value
          : unique(selected.value.flat())
  const key = fold(filter.value)
  return source.filter((t) => fold(t).includes(key))
})
const sections = computed(() =>
  !tab.value && !filter.value.trim()
    ? official.value
    : [{ title: filtered.value.length + t('advanced.amount'), content: filtered.value.slice(0, limit.value) }],
)
const states = computed(() => {
  const map = new Map<string, number>()
  selected.value.forEach((list, i) => list.forEach((t) => map.set(fold(t), i)))
  return map
})
function toggle(name: string, target = mode.value) {
  notice.value = ''
  const normalized = fold(name)
  const tag = all.value.find((t) => fold(t) === normalized) ?? name.trim()
  if (!selectable(tag) || tag.length > 128) {
    notice.value = t('advanced.syntax')
    return
  }
  const key = fold(tag)
  const has = (list: string[]) => list.some((t) => fold(t) === key)
  const remove = (list: string[]) => list.filter((t) => fold(t) !== key)
  const next = (list: string[]) => (has(list) ? remove(list) : [...list, tag])
  if (target === 2 && !has(blocked.value) && blocked.value.length >= 10) {
    notice.value = t('advanced.max')
    return
  }
  if (target !== 2 && has(blocked.value) && !ignore.value && !has(selected.value[target])) {
    notice.value = t('advanced.conflict')
    return
  }
  try {
    save({
      tags: unique([...library.value.tags, tag]),
      blocked: target === 2 ? next(blocked.value) : blocked.value,
      recent: unique([tag, ...library.value.recent]).slice(0, 30),
    })
  } catch {
    notice.value = t('advanced.storage')
    return
  }
  if (target === 2 && !has(blocked.value)) return
  include.value = target === 0 ? next(include.value) : remove(include.value)
  exclude.value = target === 1 ? next(exclude.value) : remove(exclude.value)
}
function changeTab(index: number) {
  tab.value = index
  filter.value = ''
}
function clear() {
  include.value = []
  exclude.value = []
  ignore.value = false
  notice.value = ''
}
function run() {
  if (!plan.value.error && !damaged.value) emit('run', raw.value, ignore.value)
}
</script>
<template>
  <div class="advanced">
    <div class="body">
      <input
        v-model="keyword"
        class="field"
        :placeholder="t('advanced.placeholder')"
        :aria-label="t('advanced.keyword')"
        @keydown.enter.prevent="run" />
      <div v-for="(list, i) in selected" :key="i" class="line">
        <strong>{{ labels[i] }}</strong>
        <small v-if="i === 2">
          {{ list.length }} / 10 · {{ t('advanced.used') }} {{ used }} · {{ t('advanced.left') }}
          {{ Math.max(0, 40 - used) }} · {{ t('advanced.auto') }}
        </small>
        <button v-for="tag in list" :key="tag" :data-state="i" @click="toggle(tag, i)">{{ tag }} ×</button>
      </div>
      <label>
        <input v-model="ignore" type="checkbox" />
        {{ t('advanced.ignore') }}
      </label>
      <details>
        <summary>{{ t('advanced.preview') }}</summary>
        <code>{{ plan.query }}</code>
      </details>
      <div class="choices">
        <div class="line">
          <button v-for="(label, i) in labels" :key="i" :aria-pressed="mode === i" @click="mode = i">
            {{ label }}
          </button>
        </div>
        <div class="line">
          <input
            v-model="filter"
            type="search"
            class="field"
            :aria-label="t('advanced.find')"
            :placeholder="t('advanced.filter')"
            @keydown.enter.prevent="toggle(filter)" />
          <button :disabled="!filter.trim()" @click="toggle(filter)">{{ t('advanced.add') }}</button>
        </div>
        <div class="line">
          <button
            v-for="(label, i) in [
              t('advanced.official'),
              t('advanced.all'),
              t('advanced.recent'),
              t('advanced.long'),
              t('advanced.selected'),
            ]"
            :key="i"
            :aria-pressed="tab === i && !filter"
            @click="changeTab(i)">
            {{ label }}
          </button>
        </div>
      </div>
      <section v-for="group in sections" :key="group.title">
        <small>{{ group.title }}</small>
        <div class="line">
          <button v-for="tag in group.content" :key="tag" :data-state="states.get(fold(tag))" @click="toggle(tag)">
            {{ signs[states.get(fold(tag)) ?? -1] }}{{ tag }}
          </button>
        </div>
      </section>
      <button v-if="(filter.trim() || tab) && filtered.length > limit" @click="limit += 100">
        {{ t('advanced.more') }}
      </button>
      <TagTransfer />
    </div>
    <footer>
      <div v-if="damaged || notice || plan.error" role="status">
        {{ damaged ? t('advanced.broken') : notice || plan.error }}
      </div>
      <div class="line">
        <b :class="{ warn: plan.size >= 32 }">{{ plan.size }} / 40</b>
        <button @click="clear">{{ t('advanced.clear') }}</button>
        <button class="go" :disabled="!!plan.error || damaged" @click="run">{{ t('advanced.run') }}</button>
      </div>
    </footer>
  </div>
</template>
<style scoped>
.advanced {
  --accent: var(--ui-accent, var(--m-primary, #4781dc));
  display: flex;
  flex-direction: column;
  height: min(70vh, 710px);
  font-size: 14px;
  overflow-wrap: anywhere;
  line-height: 1.55;
}
.body {
  overflow: auto;
  overscroll-behavior: contain;
  min-height: 0;
  padding: 4px 6px;
  flex: 1;
}
.line {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin: 8px 0;
}
.advanced :deep(button),
.field {
  background: transparent;
  color: inherit;
  border: 1px solid color-mix(in srgb, currentColor 25%, transparent);
  border-radius: 9px;
  min-height: 34px;
  padding: 5px 10px;
  font: inherit;
  cursor: pointer;
}
.field {
  box-sizing: border-box;
  width: 100%;
  flex: 1;
  min-width: 80px;
  cursor: text;
}
.advanced :deep(button:disabled) {
  opacity: 0.48;
  cursor: default;
}
.advanced :deep(summary) {
  cursor: pointer;
  padding: 10px 0;
  font-weight: 600;
}
.advanced :deep(details) {
  margin: 6px 0;
  border-bottom: 1px solid color-mix(in srgb, currentColor 16%, transparent);
}
.advanced :deep(button[aria-pressed='true']),
.advanced .go {
  background: color-mix(in srgb, var(--accent) 22%, transparent);
  border-color: var(--accent);
  font-weight: bold;
}
.advanced [data-state] {
  border-color: var(--mark);
  background: color-mix(in srgb, var(--mark) 18%, transparent);
}
[data-state='0'] {
  --mark: #209966;
}
[data-state='1'] {
  --mark: #db5454;
}
[data-state='2'] {
  --mark: #ac72df;
}
small {
  opacity: 0.82;
}
footer {
  border-top: 1px solid color-mix(in srgb, currentColor 20%, transparent);
  padding-top: 6px;
}
footer b {
  margin-right: auto;
}
.warn,
[role='status'] {
  color: var(--ui-danger, #d66b36);
}
@media (max-width: 560px) {
  .advanced {
    font-size: 13px;
    height: 68vh;
  }
  .advanced :deep(button) {
    min-height: 38px;
    padding: 5px 7px;
  }
  .line {
    gap: 4px;
  }
}
</style>
