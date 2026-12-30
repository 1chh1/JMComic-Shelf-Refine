<script setup lang="ts">
import UtilityDrawer from '../desktop/UtilityDrawer.vue'
import { useI18n } from '../i18n.ts'
const { t } = useI18n()
import AboutContent from './AboutContent.vue'

const showing = defineModel<boolean>('showing', { required: true })
</script>

<template>
  <UtilityDrawer v-model:showing="showing" :title="t('app.about')">
    <div class="p-6"><AboutContent /></div>
  </UtilityDrawer>
</template>
