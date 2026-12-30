import { ref, watch } from 'vue'

export const night = ref(false)
try { night.value = localStorage.getItem('mobile.night') === '1' } catch { /* session only */ }
watch(night, enabled => {
  document.documentElement.classList.toggle('night', enabled)
  try { localStorage.setItem('mobile.night', enabled ? '1' : '0') } catch { /* session only */ }
  const bridge = (window as Window & {JMGallery?: {setNight?: (value:boolean)=>void}}).JMGallery
  bridge?.setNight?.(enabled)
}, { immediate:true })
