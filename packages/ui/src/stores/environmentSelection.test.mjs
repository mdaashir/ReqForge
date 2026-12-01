import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const storeSource = readFileSync(new URL('./environmentStore.ts', import.meta.url), 'utf8')
const appSource = readFileSync(
  new URL('../../../../apps/desktop/src/App.tsx', import.meta.url),
  'utf8'
)

test('active environment selection is persisted independently of environment contents', () => {
  assert.match(storeSource, /name: 'reqforge-environment-selection'/)
  assert.match(
    storeSource,
    /partialize:\s*\(state\)\s*=>\s*\(\{\s*activeEnvironmentId:\s*state\.activeEnvironmentId\s*\}\)/
  )
  assert.doesNotMatch(storeSource, /partialize: \(state\) => \(\{ environments:/)
})

test('loading environments preserves a valid saved selection and clears a missing one', () => {
  assert.match(
    storeSource,
    /activeEnvironmentId: environments\.some\([\s\S]*?environment\.id === state\.activeEnvironmentId[\s\S]*?\? state\.activeEnvironmentId\s*: null/
  )
  assert.match(
    storeSource,
    /id === null\s*\|\|\s*state\.environments\.some\(\(environment\)\s*=>\s*environment\.id === id\)/
  )
})

test('startup applies the backend environment list even when it is empty', () => {
  assert.match(appSource, /const envNames = await invoke<string\[]>\('list_environments'\)/)
  assert.match(appSource, /setEnvironments\(valid\)/)
  assert.doesNotMatch(appSource, /if \(valid\.length > 0\)\s*\{\s*setEnvironments\(valid\)/)
})
