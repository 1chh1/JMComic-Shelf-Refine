import { createHash } from 'node:crypto'
import { access, mkdir, mkdtemp, readFile, rename, rm, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import * as tls from 'node:tls'
import { fileURLToPath } from 'node:url'
import { unzipSync, zipSync } from 'fflate'

const release = '20250915'
const platform = {
  win32: { name: 'windows', sha256: '7425be94b94e4c8f37a1e433ac0e0100c43790e2c37418f4b65d8235adfbdc87' },
  darwin: { name: 'macos', sha256: 'a5b58b239eb3aa030db5464f6759637fe412d8c07891a4346ea57f708b514d42' },
  linux: { name: 'linux', sha256: '848e0fba55657d34da90b775b8139e9806dc754798b029f95e106ba8850a731f' },
}[process.platform]

if (platform === undefined || (process.arch !== 'x64' && process.platform !== 'darwin')) process.exit(0)

const { name, sha256 } = platform
const directory = fileURLToPath(new URL('../src-tauri/target/waifu2x/', import.meta.url))
const destination = join(directory, `${release}-${name}.zip`)
if (
  await access(destination).then(
    () => true,
    () => false,
  )
)
  process.exit(0)

const archiveName = `waifu2x-ncnn-vulkan-${release}-${name}`
const cachedArchive = process.env.JM_SHELF_WAIFU_ARCHIVE
const source = `https://github.com/nihui/waifu2x-ncnn-vulkan/releases/download/${release}/${archiveName}.zip`
console.log(`Preparing the bundled Waifu2x engine for ${name}…`)

async function download() {
  if (typeof tls.setDefaultCACertificates === 'function') {
    tls.setDefaultCACertificates([...tls.getCACertificates('default'), ...tls.getCACertificates('system')])
  }
  const response = await fetch(source, { signal: AbortSignal.timeout(180_000) })
  if (!response.ok) throw new Error(`Waifu2x download returned HTTP ${response.status}`)
  return Buffer.from(await response.arrayBuffer())
}

const archive = cachedArchive === undefined ? await download() : await readFile(cachedArchive)
if (createHash('sha256').update(archive).digest('hex') !== sha256) {
  throw new Error('Waifu2x release archive failed SHA-256 verification')
}

const model = 'models-upconv_7_anime_style_art_rgb/scale2.0x_model'
const files = ['LICENSE', `${model}.param`, `${model}.bin`]
if (name === 'windows') files.push('waifu2x-ncnn-vulkan.exe', 'vcomp140.dll')
else files.push('waifu2x-ncnn-vulkan')

const prefix = `${archiveName}/`
const expected = new Set(files.map((file) => prefix + file))
const entries = unzipSync(archive, { filter: ({ name }) => expected.has(name) })
const selected = {}
for (const file of files) {
  const contents = entries[prefix + file]
  if (contents === undefined || contents.length === 0) throw new Error(`Missing Waifu2x file ${file}`)
  selected[file] = contents
}

await mkdir(directory, { recursive: true })
const staging = await mkdtemp(join(directory, 'staging-'))
try {
  const staged = join(staging, 'engine.zip')
  await writeFile(staged, zipSync(selected, { level: 6 }))
  await rename(staged, destination)
} finally {
  await rm(staging, { force: true, recursive: true })
}
