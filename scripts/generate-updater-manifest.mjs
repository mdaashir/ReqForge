import { readFile, readdir, writeFile } from 'node:fs/promises'
import { basename, join } from 'node:path'

const [assetDir, version, repository] = process.argv.slice(2)
if (!assetDir || !version || !repository) {
  throw new Error('Usage: generate-updater-manifest.mjs <asset-dir> <version> <owner/repo>')
}

const signatures = (await readdir(assetDir)).filter((name) => name.endsWith('.sig'))
const platforms = {}

function platformFor(filename) {
  if (filename.endsWith('.msi.zip')) return 'windows-x86_64-msi'
  if (filename.endsWith('-setup.exe.zip')) return 'windows-x86_64-nsis'
  if (filename.endsWith('.app.tar.gz')) {
    if (filename.includes('aarch64')) return 'darwin-aarch64-app'
    if (filename.includes('x64')) return 'darwin-x86_64-app'
  }
  if (filename.endsWith('.AppImage.tar.gz')) return 'linux-x86_64-appimage'
  if (filename.endsWith('.deb.tar.gz')) return 'linux-x86_64-deb'
  if (filename.endsWith('.rpm.tar.gz')) return 'linux-x86_64-rpm'
  return null
}

for (const signatureName of signatures) {
  const archiveName = signatureName.slice(0, -'.sig'.length)
  const target = platformFor(archiveName)
  if (!target) throw new Error(`Unrecognized updater archive: ${signatureName}`)
  if (platforms[target]) throw new Error(`Duplicate updater target: ${target}`)

  const signature = (await readFile(join(assetDir, signatureName), 'utf8')).trim()
  if (!signature) throw new Error(`Empty updater signature: ${signatureName}`)
  platforms[target] = {
    url: `https://github.com/${repository}/releases/download/v${version}/${basename(archiveName)}`,
    signature,
  }
}

const requiredCoverage = [
  ['windows-x86_64-msi', 'windows-x86_64-nsis'],
  ['darwin-x86_64-app'],
  ['darwin-aarch64-app'],
  ['linux-x86_64-appimage', 'linux-x86_64-deb', 'linux-x86_64-rpm'],
]
for (const alternatives of requiredCoverage) {
  if (!alternatives.some((target) => platforms[target])) {
    throw new Error(`Missing updater target: ${alternatives.join(' or ')}`)
  }
}

await writeFile(
  join(assetDir, 'latest.json'),
  `${JSON.stringify({ version, notes: '', platforms }, null, 2)}\n`
)
console.log(`Generated updater manifest for ${Object.keys(platforms).length} platform targets`)
