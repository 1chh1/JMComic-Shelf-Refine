<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useMessage } from 'naive-ui'
import { PhPlus, PhCheck, PhCaretDown } from '@phosphor-icons/vue'
import { useAuthorFollowing } from '../../shared/useAuthorFollowing'
import { useStore } from '../../store'
import { t } from '../../i18n'
import MobileSheet from './MobileSheet.vue'

const props = defineProps<{author: string | string[]}>()
const store = useStore()
const following = useAuthorFollowing()
const message = useMessage()
const showing = ref(false)
const remove = ref('')
const saving = ref(false)
const choices = computed(() => following.choices(props.author))
const count = computed(() => choices.value.filter(a => a.following).length)
const label = computed(() => {
  if (!store.userProfile) return t('following.loginFollow')
  if (!following.ready) return t(following.busy ? 'following.loading' : 'following.retry')
  if (choices.value.length > 1 && count.value) return t('following.multi', {n:count.value, all:choices.value.length})
  return t(count.value ? 'following.followed' : 'following.follow')
})
watch(() => store.userProfile?.uid, () => { showing.value = false; remove.value = '' })
function open() {
  if (!following.ready) return following.refresh()
  remove.value = ''
  if (choices.value.length === 1) return choose(choices.value[0].name)
  showing.value = true
}
function choose(name:string) {
  if (following.isFollowing(name)) {
    remove.value = name
    showing.value = true
  } else void save(name, true)
}
async function save(name:string, desired:boolean) {
  const uid = store.userProfile?.uid
  if (!uid || saving.value || following.busy || !name) return
  saving.value = true
  try {
    const ok = await following.setFollowing(name, desired)
    if (store.userProfile?.uid !== uid) return
    if (ok) {
      showing.value = false
      message.success(t(desired ? 'following.added' : 'following.removed', {name}))
    } else if (following.error) message.error(following.error)
  } finally { saving.value = false }
}
</script>

<template>
  <button v-if="choices.length" type="button" class="mobile-follow" :class="{on: count}"
    :disabled="!store.userProfile || following.busy || saving" @click="open">
    <PhCheck v-if="count"/><PhPlus v-else/>{{label}}<PhCaretDown v-if="choices.length > 1"/>
  </button>
  <MobileSheet v-model:showing="showing" :busy="saving"
    :title="t(remove ? 'following.unfollow' : 'following.follow')">
    <template v-if="remove">
      <p class="confirm-text">{{ t('following.ask',{name:remove}) }}</p>
      <div class="confirm-buttons">
        <button type="button" :disabled="saving" @click="showing=false">{{t('authorTransfer.cancel')}}</button>
        <button type="button" :disabled="saving" @click="save(remove,false)">{{t('following.unfollow')}}</button>
      </div>
    </template>
    <button v-for="a in remove ? [] : choices" :key="a.name" type="button" class="author-choice"
      :disabled="saving" @click="choose(a.name)">
      <span>{{a.name}}</span><strong>{{t(a.following?'following.followed':'following.follow')}}</strong>
    </button>
  </MobileSheet>
</template>

<style scoped>
button.mobile-follow { display:inline-flex; flex:none; align-items:center; align-self:flex-start; justify-content:center; gap:4px; border:0; border-radius:20px; min-height:36px; padding:5px 11px; font-size:13px; white-space:nowrap; color:var(--m-accent, #b24918); background:var(--ui-tint, var(--m-panel, #fff3eb)); font-weight:600 }
button.mobile-follow.on { background:var(--m-panel, #f5f6f8); color:var(--m-muted, #616977) }
button:disabled { opacity:.58 }
.author-choice,.confirm-buttons button { display:flex; align-items:center; justify-content:space-between; gap:10px; text-align:left; border:0; background:var(--m-panel, #f5f6f8); border-radius:12px; min-height:48px; padding:10px 14px; color:var(--m-ink, #20232b); flex:none }
.author-choice span,.confirm-text { overflow-wrap:anywhere; min-width:0 }
.author-choice strong { flex:none; color:var(--m-accent, #b24918); font-size:13px }
.confirm-text { margin:4px 0 10px; line-height:1.65 }
.confirm-buttons { display:flex; gap:10px }
.confirm-buttons button { flex:1; justify-content:center }
.confirm-buttons button:last-child { color:var(--m-accent, #b24918); background:var(--ui-tint, var(--m-panel, #fff3eb)) }
</style>
