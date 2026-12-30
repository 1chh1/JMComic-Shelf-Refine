<script setup lang="ts">
import {night} from './theme'
import {darkTheme} from 'naive-ui'
import { computed } from 'vue'
import {
  GlobalThemeOverrides,
  NConfigProvider,
  NDialogProvider,
  NMessageProvider,
  NModalProvider,
  NNotificationProvider,
  zhCN,
  zhTW,
} from 'naive-ui'
import MobileShell from './MobileShell.vue'
import { locale } from '../i18n.ts'
const naiveLocale = computed(() => ({ 'zh-CN': zhCN, 'zh-TW': zhTW })[locale.value])

const themeOverrides: GlobalThemeOverrides = {
  common: {
    primaryColor: '#FF7A00',
    primaryColorHover: '#FFB152',
    primaryColorPressed: '#D96200',
    primaryColorSuppl: '#FFB152',
    borderRadius: '4px',
    borderRadiusSmall: '3px',
    heightMedium: '32px',
  },
  Button: {
    paddingSmall: '0 8px',
    paddingMedium: '0 12px',
  },
}
</script>

<template>
  <n-config-provider :theme="night ? darkTheme : null" :theme-overrides="themeOverrides" :locale="naiveLocale">
    <n-modal-provider>
      <n-notification-provider placement="bottom-right" :max="3">
        <n-message-provider :closable="true">
          <n-dialog-provider>
            <mobile-shell />
          </n-dialog-provider>
        </n-message-provider>
      </n-notification-provider>
    </n-modal-provider>
  </n-config-provider>
</template>

<style>
/* 关闭按钮只作为滑动的程序化入口，不给用户看 */
.n-message .n-base-close,
.n-notification .n-base-close {
  opacity: 0;
  pointer-events: none;
}
</style>
