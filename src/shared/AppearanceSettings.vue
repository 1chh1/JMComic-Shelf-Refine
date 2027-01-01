<script setup lang="ts">
import { useI18n } from '../i18n'
import { appearance, effects, palettes, resetAppearance, setEffect, setMotion, setTheme, themes } from './appearance'

defineProps<{ mobile?: boolean }>()
const { t } = useI18n()
</script>

<template>
  <section class="appearance" :class="{ compact: mobile }" :aria-label="t('appearance.title')">
    <div class="heading">
      <strong>{{ t('appearance.title') }}</strong>
      <button type="button" class="restore" @click="resetAppearance">{{ t('appearance.reset') }}</button>
    </div>
    <div class="caption">{{ t('appearance.colors') }}</div>
    <div class="swatches">
      <button
        v-for="id in themes"
        :key="id"
        type="button"
        :aria-pressed="appearance.theme === id"
        :style="{ background: palettes[id][0], color: palettes[id][4] ? '#f4f4f8' : '#252631' }"
        @click="setTheme(id)">
        <span
          class="sample"
          aria-hidden="true"
          :style="{ background: palettes[id][1], borderLeftColor: palettes[id][2] }">
          {{ appearance.theme === id ? '✓' : '' }}
        </span>
        {{ t('appearance.' + id) }}
      </button>
    </div>
    <div class="caption">{{ t('appearance.effects') }}</div>
    <div class="effects">
      <button
        v-for="id in effects"
        :key="id"
        type="button"
        :aria-pressed="appearance.effect === id"
        @click="setEffect(id)">
        {{ t('appearance.' + id) }}
      </button>
    </div>
    <label class="motion">
      {{ t('appearance.motion') }}
      <input
        type="checkbox"
        :checked="appearance.motion"
        @change="setMotion(($event.target as HTMLInputElement).checked)" />
    </label>
  </section>
</template>

<style scoped>
.appearance {
  margin: 16px 0;
  min-width: 0;
  container-type: inline-size;
  font-size: 14px;
}
.heading,
.motion {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.appearance button {
  font: inherit;
  cursor: pointer;
  color: inherit;
  background: none;
  border: 1px solid #8886;
  border-radius: 10px;
  padding: 7px 2px;
}
.appearance .restore {
  color: var(--appearance-hot);
  font-size: 13px;
  border: 0;
}
.caption {
  margin: 10px 0 7px;
}
.swatches,
.effects {
  display: grid;
  gap: 8px;
  grid-template-columns: repeat(4, minmax(0, 1fr));
}
.compact .swatches {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
@container (max-width: 360px) {
  .swatches {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
.sample {
  display: block;
  height: 22px;
  line-height: 22px;
  width: 82%;
  margin: 0 auto 5px;
  border-radius: 5px;
  border-left: 20px solid;
  box-shadow: 0 1px 4px #0003;
}
.effects {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.appearance button[aria-pressed='true'] {
  box-shadow: 0 0 0 2px var(--appearance-hot);
  font-weight: 600;
}
.appearance button:focus-visible {
  outline: 2px dashed currentColor;
  outline-offset: 3px;
}
.motion {
  margin-top: 14px;
  cursor: pointer;
}
.motion input {
  width: 18px;
  height: 18px;
  accent-color: var(--appearance-hot);
}
.compact button {
  min-height: 42px;
}
</style>
