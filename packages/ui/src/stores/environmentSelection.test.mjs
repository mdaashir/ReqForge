import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { resolveActiveEnvironmentId } from './environmentSelection.ts'

const storeSource = readFileSync(new URL('./environmentStore.ts', import.meta.url), 'utf8')
const appSource = readFileSync(
  new URL('../../../../apps/desktop/src/App.tsx', import.meta.url),
  'utf8'
)

const staging = {
  id: 'staging-id',
  name: 'staging',
  variables: [],
  created_at: '2026-01-01T00:00:00.000Z',
  updated_at: '2026-01-01T00:00:00.000Z',
}

test('a saved selection survives until the environment list has loaded', () => {
  assert.equal(resolveActiveEnvironmentId(staging.id, [], false), staging.id)
})

test('the loaded list retains an existing selection and clears a stale one', () => {
  assert.equal(resolveActiveEnvironmentId(staging.id, [staging], true), staging.id)
  assert.equal(resolveActiveEnvironmentId('removed-id', [staging], true), null)
})

test('explicit No environment remains null and startup applies an empty list', () => {
  assert.equal(resolveActiveEnvironmentId(null, [staging], true), null)
  assert.match(
    storeSource,
    /partialize: \(state\) => \(\{ activeEnvironmentId: state\.activeEnvironmentId \}\)/
  )
  assert.match(appSource, /const envNames = await invoke<string\[]>\('list_environments'\)/)
  assert.match(appSource, /setEnvironments\(valid\)/)
  assert.doesNotMatch(appSource, /if \(valid\.length > 0\)\s*\{\s*setEnvironments\(valid\)/)
})
