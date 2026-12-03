import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const app = readFileSync(new URL('./App.tsx', import.meta.url), 'utf8')
const settings = readFileSync(
  new URL('../../../packages/ui/src/stores/settingsStore.ts', import.meta.url),
  'utf8'
)
const resolver = readFileSync(
  new URL('../../../packages/ui/src/lib/requestSettings.ts', import.meta.url),
  'utf8'
)

test('desktop exposes persistent SSL verification setting with secure default', () => {
  assert.match(app, /checked=\{verifySsl\}/)
  assert.match(app, /updateSetting\('verifySsl', event\.target\.checked\)/)
  assert.match(settings, /verifySsl: true/)
})

test('SSL setting reaches the Rust request settings payload', () => {
  assert.match(resolver, /verify_ssl: request\.verifySSL \?\? defaults\.verifySsl/)
})
