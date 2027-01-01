// Runs in the offline desktop harness with manually completed native calls.
module.exports=async(p,assert)=>{
  const toggle=()=>p.getByRole('button',{name:'超分 ×2'}).click()
  const key=k=>p.keyboard.press(k)
  const finish=()=>p.evaluate(()=>window.finishPage())
  const jobs=()=>p.evaluate(()=>calls.filter(([k])=>k==='upscale_reader_page').map(([,a])=>[a.token,a.index]))
  const expected=[]
  async function next(token,index){
    await p.waitForFunction(()=>!!window.finishPage)
    expected.push([token,index])
    assert.deepEqual(await jobs(),expected)
  }
  const enhanced=async value=>p.waitForFunction(v=>{
    const img=document.querySelector('img.paged-image')
    return img?.complete && img.naturalWidth>0 && img.src.startsWith('blob:')===v
  },value)
  await enhanced(false)
  await toggle()
  for(const i of [0,1,2]){await next(123,i);await finish()}
  await enhanced(true)
  await p.waitForTimeout(230)
  assert.deepEqual(await jobs(),expected)
  await key('ArrowRight');await enhanced(true)
  await next(123,3)
  await key('ArrowLeft');await enhanced(true)
  await key('ArrowRight');await key('ArrowRight');await key('End')
  await enhanced(false)
  await finish();await next(123,9)
  await key('ArrowRight') // next chapter while the old chapter is still processing
  await finish();await next(124,0);await enhanced(false)
  await finish();await next(124,1);await enhanced(true)
  await toggle();await enhanced(false)
  await toggle();await finish()
  await next(124,0);await enhanced(false)
  await finish();await next(124,1) // old result did not populate the new cache
  await toggle();await finish();await enhanced(false)
  await p.waitForTimeout(260)
  assert.deepEqual(await jobs(),expected)
  await toggle();await next(124,0)
  await key('Escape');await p.locator('img.paged-image').waitFor({state:'hidden'})
  await finish();await p.waitForTimeout(250)
  assert.deepEqual(await jobs(),expected)
  console.log('PASS default paged, serial +2, back cache, jump, chapter, toggle and close isolation')
}
