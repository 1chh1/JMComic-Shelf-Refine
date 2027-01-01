<script setup lang="ts">
import { ref } from 'vue'
import { changeAccount, authAttempt } from '../accounts'
import { NDialog, NInput, NModal, useMessage } from 'naive-ui'
import { useStore } from '../../store.ts'
import { useI18n } from '../../i18n.ts'


const store = useStore()
const { t } = useI18n()

const message = useMessage()

const showing = defineModel<boolean>('showing', { required: true })

const username = ref('')
const password = ref('')
/// 正在登录：回车与「确定」可能同时触发，这里只放一次请求过去
const submitting = ref<boolean>(false)

async function onLogin() {
  if (store.config === undefined || submitting.value) {
    return
  }
  if (username.value === '') {
    message.error(t('login.needUsername'))
    return
  }
  if (password.value === '') {
    message.error(t('login.needPassword'))
    return
  }

  submitting.value = true
  try {
    await changeAccount({kind:'login',username:username.value.trim(),password:password.value})
    message.success(t('login.success'))
    showing.value = false
  } catch(e) {
    message.error(String(e))
  } finally {
    password.value=''
    submitting.value=false
  }
}
</script>

<template>
  <n-modal v-model:show="showing" :mask-closable="!submitting" :close-on-esc="!submitting">
    <n-dialog
      :showIcon="false"
      :title="t('login.title')"
      :positive-text="submitting && authAttempt ? '登录中（'+authAttempt+'/3）' : t('login.submit')"
      :loading="submitting"
      @positive-click="onLogin"
      @close="!submitting && (showing = false)"
      @keydown.enter="onLogin">
      <div class="flex flex-col gap-2">
        <n-input :placeholder="t('login.username')" :input-props="{ 'aria-label': t('login.username') }" v-model:value="username" />
        <n-input :placeholder="t('login.password')" :input-props="{ 'aria-label': t('login.password') }" v-model:value="password" type="password" />
        <small>登录后切换到此账号。仅加密保存会话，不保存密码。连续七天未使用需重新登录。</small>
      </div>
    </n-dialog>
  </n-modal>
</template>
