import assert from 'node:assert/strict'
import test from 'node:test'
import { resolveRequestSettings } from './requestSettings.ts'

const defaults = {
  defaultTimeoutMs: 30000,
  followRedirects: true,
  verifySsl: true,
}

test('unset request settings inherit global desktop defaults', () => {
  assert.deepEqual(resolveRequestSettings({}, defaults), {
    timeout_ms: 30000,
    follow_redirects: true,
    verify_ssl: true,
  })
})

test('explicit request settings override global defaults including false booleans', () => {
  assert.deepEqual(
    resolveRequestSettings({ timeout: 5000, followRedirects: false, verifySSL: false }, defaults),
    { timeout_ms: 5000, follow_redirects: false, verify_ssl: false }
  )
})

test('resolved settings use the Rust request wire field names', () => {
  const settings = resolveRequestSettings({}, defaults)
  assert.deepEqual(Object.keys(settings), ['timeout_ms', 'follow_redirects', 'verify_ssl'])
})
