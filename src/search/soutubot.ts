import { useDialog, useMessage } from 'naive-ui'
import { commands } from '../bindings'
import { useStore } from '../store'
import { useI18n } from '../i18n'

export function useSoutubot() {
  const store = useStore()
  const dialog = useDialog()
  const message = useMessage()
  const {t} = useI18n()
  async function launch(browser:boolean) {
    try {
      const result = await commands.openSoutubotWindow(browser)
      if (result.status==='ok') return
    } catch { /* show fallback even if the platform command is unavailable */ }
    if (browser) message.error(t('soutu.failed'))
    else dialog.warning({title:t('soutu.title'),content:t('soutu.failed'),positiveText:t('soutu.browser'),
      negativeText:t('common.cancel'),onPositiveClick:()=>launch(true)})
  }
  return (browser=false)=>{
    if (store.soutuNotified) return launch(browser)
    dialog.info({title:t('soutu.title'),content:t('soutu.notice'),
      positiveText:browser?t('soutu.browser'):t('soutu.open'),negativeText:t('common.cancel'),
      onPositiveClick:()=>{store.acknowledgeSoutu();void launch(browser)}})
  }
}
