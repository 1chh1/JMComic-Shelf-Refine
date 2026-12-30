// Only metadata at the edges is removed. Never treat a chapter or a subtitle as a group.
const noise = /^(?:.*(?:汉化|漢化|翻译组|翻譯組|翻訳組|嵌字组|嵌字組|扫图组|掃圖組).*|中[国國]翻[訳譯译]|中文(?:版|翻译|翻譯)?|简体中文|繁體中文|chinese|english|日文版|DL(?:版)?|digital|無修正|无修正|uncensored|C\d{2,3}|COMITIA\s*\d+)$/i
const prefix = /^(?:\[([^\[\]]{1,150})\]|【([^【】]{1,150})】|\(([^()]{1,150})\)|（([^（）]{1,150})）)\s*/
const suffix = /\s*(?:\[([^\[\]]{1,150})\]|【([^【】]{1,150})】|\(([^()]{1,150})\)|（([^（）]{1,150})）)$/
function value(match:RegExpMatchArray) {
  return match.slice(1).find(Boolean)?.trim() || ''
}
export function sourceTitle(raw:string) {
  const original = raw.trim()
  let title = original.replace(/\.(?:cbz|zip|rar|7z|pdf|jpe?g|webp|png)$/i,'').trim()
  let author = ''
  for (let i=0;i<20;i++) {
    const end = title.match(suffix)
    if (end && noise.test(value(end))) { title=title.slice(0,end.index).trim(); continue }
    const start = title.match(prefix)
    if (!start) break
    const token = value(start)
    const rest = title.slice(start[0].length).trim()
    if (noise.test(token)) { title=rest; continue }
    if (!rest && /^[【[]/.test(title)) { title=token; break }
    if (author || !title.startsWith('[') || /^(?:第?\d+|前篇|后篇|後篇|上篇|下篇|番外|序章|vol\.|part\s)/i.test(token)) break
    author = token.match(/[（(]([^()（）]+)[)）]$/)?.[1] || token
    title = rest
  }
  return {title:title || original,author:title ? author : ''}
}
