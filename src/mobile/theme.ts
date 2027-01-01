import { computed, watch, watchEffect } from 'vue'
import { applyAppearance, colors, isDark, setDarkMode } from '../shared/appearance'

export const night = computed({ get: () => isDark.value, set: setDarkMode })
watchEffect(applyAppearance)
interface BarBridge {
  setNight?: (dark: boolean) => void
  setSystemPalette?: (rgb: number, dark: boolean) => void
}

watch(colors, ({ custom, page, dark }) => {
  document.documentElement.classList.toggle('night', dark)
  const bridge = (window as Window & { JMGallery?: BarBridge }).JMGallery
  if (bridge?.setSystemPalette) {
    try {
      const background = custom ? page : dark ? '#18191e' : '#ffffff'
      bridge.setSystemPalette(parseInt(background.slice(1), 16), dark)
      return
    } catch { /* Older hosts can still apply icon contrast. */ }
  }
  bridge?.setNight?.(dark)
}, { immediate: true })
