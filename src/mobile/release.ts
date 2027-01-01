export const project='https://github.com/1chh1/JMComic-Shelf-Refine'
export type Release=[string,string[]]

function parts(version:string){
  if(!/^\d+\.\d+\.\d+$/.test(version))throw Error('format')
  const values=version.split('.').map(Number)
  if(!values.every(Number.isSafeInteger))throw Error('format')
  return values
}
export function newer(current:string,[tag,assets]:Release){
  const apks=assets.filter(a=>/^JMComic-Shelf-Refine-.*-Android-arm64(?:-[\w-]+)?\.apk$/i.test(a))
  if(!apks.length)throw Error('apk')
  const versions=apks.map(a=>a.match(/^JMComic-Shelf-Refine-v(\d+\.\d+\.\d+)-Android-arm64(?:-login-fix|-fix)?\.apk$/i)?.[1])
  const android=tag.match(/(?:^|-)android-v?(\d+\.\d+\.\d+)(?:-login-fix|-fix)?$/i)?.[1]
  if(!android||versions.some(v=>!v))throw Error('format')
  if(versions.some(v=>v!==android))throw Error('conflict')
  const local=parts(current)
  const diff=parts(android).map((n,i)=>n-local[i]!).find(n=>n!==0)
  return (diff??0)>0?android:''
}
