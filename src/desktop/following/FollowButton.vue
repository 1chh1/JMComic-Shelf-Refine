<script setup lang="ts">
import { computed } from 'vue'
import { NDropdown, useDialog, useMessage } from 'naive-ui'
import { PhCheck, PhPlus, PhCaretDown } from '@phosphor-icons/vue'
import { useAuthorFollowing } from '../../shared/useAuthorFollowing'
import { useStore } from '../../store'
import { t } from '../../i18n'

const props = defineProps<{ author: string | string[] }>()
const store = useStore()
const list = useAuthorFollowing()
const dialog = useDialog()
const message = useMessage()
const choices = computed(() => list.choices(props.author))
const count = computed(() => choices.value.filter(a => a.following).length)
const multi = computed(() => choices.value.length > 1)
const options = computed(() => choices.value.map(a => ({
  key: a.name, label: (a.following ? '✓ ' : '＋ ') + a.name,
})))
const label = computed(() => {
  if (!store.userProfile) return t('following.loginFollow')
  if (list.busy && !list.ready) return t('following.loading')
  if (!list.ready) return t('following.retry')
  if (multi.value && count.value) return t('following.multi', { n: count.value, all: choices.value.length })
  return t(count.value ? 'following.followed' : 'following.follow')
})

async function choose(name: string) {
  const uid = store.userProfile?.uid
  if (!uid) return
  const current = list.authors.find(a => a.name === name)
  async function apply() {
    if (uid !== store.userProfile?.uid || list.busy || !list.ready ||
        list.authors.find(a => a.name === name)?.followedAt !== current?.followedAt) return
    const ok = await list.setFollowing(name, !current)
    if (uid !== store.userProfile?.uid) return
    if (ok) message.success(t(current ? 'following.removed' : 'following.added', { name }))
    else if (list.error) message.error(list.error)
  }
  if (!current) return apply()
  dialog.warning({ title: t('following.unfollow'), content: t('following.ask', { name }),
    negativeText: t('authorTransfer.cancel'), positiveText: t('following.unfollow'), onPositiveClick: apply })
}
</script>

<template>
  <span v-if="choices.length" class="follow-control">
    <n-dropdown v-if="multi && store.userProfile && list.ready" trigger="click" :options="options" @select="choose">
      <button type="button" :disabled="list.busy" :class="{ on: count }">
        <PhPlus v-if="!count"/><PhCheck v-else/>{{ label }}<PhCaretDown/>
      </button>
    </n-dropdown>
    <button v-else type="button" :disabled="!store.userProfile || list.busy" :class="{ on: count }"
      :title="!list.ready ? list.error : count ? t('following.unfollow') : label"
      @click="list.ready ? choose(choices[0].name) : list.refresh()">
      <PhCheck v-if="count"/><PhPlus v-else/>{{ label }}
    </button>
  </span>
</template>

<style scoped>
.follow-control { display: inline-flex; flex: none; }
.follow-control button { display:inline-flex; align-items:center; gap:4px; cursor:pointer; color:var(--shell-hot); background:var(--shell-tint); border:1px solid transparent; padding:4px 10px; border-radius:20px; font-size:13px; font-weight:600; white-space:nowrap; }
.follow-control .on { background:transparent; color:var(--shell-dim); border-color:var(--shell-edge); }
.follow-control button:enabled:hover { border-color:var(--shell-accent); color:var(--shell-hot) }
.follow-control button:disabled { opacity:.65; cursor:default }
</style>
