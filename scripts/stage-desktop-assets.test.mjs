import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const script = fileURLToPath(new URL('./stage-desktop-assets.mjs', import.meta.url))

// File names as the Tauri bundler writes them with createUpdaterArtifacts: true.
const signed = [
  'desktop-x86_64-pc-windows-msvc/msi/ReqForge_1.2.3_x64_en-US.msi',
  'desktop-x86_64-pc-windows-msvc/nsis/ReqForge_1.2.3_x64-setup.exe',
  'desktop-x86_64-apple-darwin/macos/ReqForge.app.tar.gz',
  'desktop-aarch64-apple-darwin/macos/ReqForge.app.tar.gz',
  'desktop-x86_64-unknown-linux-gnu/appimage/ReqForge_1.2.3_amd64.AppImage',
  'desktop-x86_64-unknown-linux-gnu/deb/ReqForge_1.2.3_amd64.deb',
  'desktop-x86_64-unknown-linux-gnu/rpm/ReqForge-1.2.3-1.x86_64.rpm',
]
const unsigned = [
  'desktop-x86_64-apple-darwin/dmg/ReqForge_1.2.3_x64.dmg',
  'desktop-aarch64-apple-darwin/dmg/ReqForge_1.2.3_aarch64.dmg',
]

// What GNU tar leaves next to a file that carried extended attributes on macOS.
const appleDouble = [...signed, ...unsigned]
  .filter((file) => file.includes('apple-darwin'))
  .map((file) => `${dirname(file)}/._${file.slice(file.lastIndexOf('/') + 1)}`)

async function stage(t, omit) {
  const root = await mkdtemp(join(tmpdir(), 'reqforge-release-'))
  t.after(() => rm(root, { recursive: true, force: true }))
  const files = [...signed, ...signed.map((file) => `${file}.sig`), ...unsigned, ...appleDouble]
  for (const file of files.filter((file) => file !== omit)) {
    const path = join(root, 'artifacts', file)
    await mkdir(dirname(path), { recursive: true })
    await writeFile(path, file)
  }
  const result = spawnSync(process.execPath, [script, '1.2.3', 'owner/repo'], {
    cwd: root,
    encoding: 'utf8',
  })
  return { ...result, output: join(root, 'artifacts', 'installers') }
}

test('stages every installer and maps each updater target to its own asset', async (t) => {
  const { status, stderr, output } = await stage(t)
  assert.equal(status, 0, stderr)

  const manifest = JSON.parse(await readFile(join(output, 'latest.json'), 'utf8'))
  assert.equal(manifest.version, '1.2.3')
  assert.deepEqual(Object.keys(manifest.platforms).sort(), [
    'darwin-aarch64-app',
    'darwin-x86_64-app',
    'linux-x86_64-appimage',
    'linux-x86_64-deb',
    'linux-x86_64-rpm',
    'windows-x86_64-msi',
    'windows-x86_64-nsis',
  ])

  const assets = await readdir(output)
  for (const { url, signature } of Object.values(manifest.platforms)) {
    const asset = url.slice('https://github.com/owner/repo/releases/download/v1.2.3/'.length)
    assert.ok(assets.includes(asset), `${url} has no staged asset`)
    // Fixture files contain their own source path, so this catches a swapped pairing.
    const source = await readFile(join(output, asset), 'utf8')
    assert.equal(signature, `${source}.sig`)
  }
  assert.ok(assets.includes('ReqForge_1.2.3_x64.dmg'))
  assert.ok(assets.includes('ReqForge_1.2.3_aarch64.dmg'))
  assert.deepEqual(assets.filter((asset) => asset.startsWith('.')), [])
})

test('fails when an installer or its signature is missing', async (t) => {
  for (const omit of [signed[1], `${signed[2]}.sig`]) {
    const { status } = await stage(t, omit)
    assert.notEqual(status, 0, `staged without ${omit}`)
  }
})
