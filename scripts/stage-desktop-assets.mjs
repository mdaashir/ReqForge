// Collects the desktop installers from the unpacked bundle archives and writes the
// updater manifest. Run from the repository root of the release job.
//
// Paths are fixed rather than passed in: CodeQL treats arguments as untrusted input
// and the workflow only ever uses one layout.
import { copyFile, mkdir, readFile, readdir, writeFile } from 'node:fs/promises'

const [version, repository] = process.argv.slice(2)
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version ?? '') || !/^[\w.-]+\/[\w.-]+$/.test(repository ?? '')) {
  throw new Error('Usage: stage-desktop-assets.mjs <version> <owner/repo>')
}

// `key` is the {os}-{arch}-{installer} name the Tauri updater plugin looks up. Files
// without one are first-install downloads only. macOS names its updater archive
// ReqForge.app.tar.gz on both architectures, so it is renamed to keep the two apart.
const macos = (arch, label) => [
  { dir: 'macos', suffix: '.app.tar.gz', key: `darwin-${arch}-app`, name: `ReqForge_${label}.app.tar.gz` },
  { dir: 'dmg', suffix: '.dmg' },
]
const targets = {
  'x86_64-pc-windows-msvc': [
    { dir: 'msi', suffix: '.msi', key: 'windows-x86_64-msi' },
    { dir: 'nsis', suffix: '-setup.exe', key: 'windows-x86_64-nsis' },
  ],
  'x86_64-apple-darwin': macos('x86_64', 'x64'),
  'aarch64-apple-darwin': macos('aarch64', 'aarch64'),
  'x86_64-unknown-linux-gnu': [
    { dir: 'appimage', suffix: '.AppImage', key: 'linux-x86_64-appimage' },
    { dir: 'deb', suffix: '.deb', key: 'linux-x86_64-deb' },
    { dir: 'rpm', suffix: '.rpm', key: 'linux-x86_64-rpm' },
  ],
}

const output = 'artifacts/installers'
await mkdir(output, { recursive: true })
const platforms = {}

for (const [triple, files] of Object.entries(targets)) {
  for (const { dir, suffix, key, name } of files) {
    const source = `artifacts/desktop-${triple}/${dir}`
    // macOS tar stores extended attributes as `._<name>` files, which appear beside the
    // real installer once the archive is unpacked on Linux.
    const matches = (await readdir(source)).filter(
      (file) => !file.startsWith('.') && file.endsWith(suffix)
    )
    if (matches.length !== 1) {
      throw new Error(`Expected one *${suffix} in ${source}, found ${matches.length}`)
    }

    const asset = name ?? matches[0]
    await copyFile(`${source}/${matches[0]}`, `${output}/${asset}`)
    if (!key) continue

    const signature = (await readFile(`${source}/${matches[0]}.sig`, 'utf8')).trim()
    if (!signature) throw new Error(`Empty updater signature for ${source}/${matches[0]}`)
    await writeFile(`${output}/${asset}.sig`, `${signature}\n`)
    platforms[key] = {
      url: `https://github.com/${repository}/releases/download/v${version}/${asset}`,
      signature,
    }
  }
}

await writeFile(
  `${output}/latest.json`,
  `${JSON.stringify({ version, notes: '', platforms }, null, 2)}\n`
)
console.log(`Staged desktop installers and ${Object.keys(platforms).length} updater targets`)
