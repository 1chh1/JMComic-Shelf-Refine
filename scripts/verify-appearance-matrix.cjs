// Run in the existing offline IPC fixtures, using real settings controls.
module.exports = async (p, mobile) => {
  const assert = require('node:assert/strict')
  const panel = p.locator('.appearance:visible').first()
  await panel.waitFor()
  const total = await panel.evaluate(async (el, mobile) => {
    const root = document.documentElement
    const surface = document.querySelector(mobile ? '.shell' : '.desktop-shell')
    const bar = document.querySelector(mobile ? '.bottom-nav' : '.shell-rail')
    const ids = ['light','dark','ocean','onyx','sakura','midnight','mist','violet']
    const seen = new Set()
    const palette = new Set()
    const frame = () => new Promise(resolve=>requestAnimationFrame(resolve))
    for (const [i,b] of [...el.querySelectorAll('.swatches button')].entries()) {
      b.click()
      await frame()
      palette.add(getComputedStyle(surface).backgroundColor)
      for (const [j,option] of [...el.querySelectorAll('.effects button')].entries()) {
        option.click()
        for (const motion of [false,true]) {
          const input = el.querySelector('.motion input')
          if (input.checked !== motion) input.click()
          await frame()
          const {shelfTheme,shelfEffect,shelfMotion} = root.dataset
          const key = [shelfTheme,shelfEffect,shelfMotion].join('/')
          if (shelfTheme !== ids[i] || shelfEffect !== ['classic','modern','glass'][j] ||
              shelfMotion !== (motion?'on':'off') || !b.matches('[aria-pressed=true]') ||
              !option.matches('[aria-pressed=true]') || bar.scrollWidth>bar.clientWidth+1 ||
              el.scrollWidth>el.clientWidth+1 || !surface.isConnected ||
              (parseFloat(getComputedStyle(bar).borderRadius)>0)!==(j>0) ||
              (mobile && (getComputedStyle(bar).backdropFilter!=='none')!==(j===2)))
            throw Error('Appearance mismatch '+key+' widths '+[bar.scrollWidth,bar.clientWidth,el.scrollWidth,el.clientWidth])
          seen.add(key)
        }
      }
    }
    return [seen.size,palette.size]
  },mobile)
  assert.deepEqual(total,[48,8])
  console.log('PASS',mobile?'Android':'Windows',total)
  if (!mobile) return
  await p.locator('.bottom-nav button').first().click()
  await p.waitForTimeout(350)
  const samples = await p.locator('.slide:not([inert]) .screen-page').evaluate(async host=>{
    const grid=host.querySelector('.comic-grid')
    const card=grid.querySelector('.comic-card')
    const settings=document.querySelector('.appearance')
    const items=Array.from({length:300},(_,i)=>{
      const tile=card.cloneNode(true)
      const img=tile.querySelector('img')
      img.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(
        '<svg xmlns="http://www.w3.org/2000/svg" width="360" height="480"><rect width="360" height="480" fill="hsl('+i+',60%,45%)"/><path d="M0 0L360 480H0Z" fill="#112233"/><text x="45" y="350" font-size="60" fill="white">'+i+'</text></svg>')
      return tile
    })
    grid.append(...items)
    const result=[]
    for(const button of settings.querySelectorAll('.effects button')){
      button.click()
      host.scrollTop=0
      await new Promise(resolve=>setTimeout(resolve,300))
      const times=[]
      for(let i=0;i<91;i++){
        times.push(await new Promise(resolve=>requestAnimationFrame(resolve)))
        host.scrollTop+=48
      }
      const dt=times.slice(1).map((t,i)=>t-times[i]).sort((a,b)=>a-b)
      if(host.scrollTop<4000 || getComputedStyle(card).backdropFilter!=='none') throw Error('scroll blocked')
      host.scrollTop=host.scrollHeight
      await new Promise(resolve=>setTimeout(resolve,350))
      host.scrollTop=host.scrollHeight
      const last=items.at(-1)
      await last.querySelector('img').decode()
      if(last.getBoundingClientRect().bottom>document.querySelector('.bottom-nav').getBoundingClientRect().top+1)
        throw Error('last card covered')
      result.push([button.innerText,Math.round(dt[45]),Math.round(dt[85]),dt.filter(t=>t>50).length])
    }
    return result
  })
  console.log('Scroll median/p95 ms, >50ms intervals of 90',samples)
}
