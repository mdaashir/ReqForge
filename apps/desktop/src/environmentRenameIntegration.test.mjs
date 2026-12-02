import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const manager = readFileSync(
  new URL('../../../packages/ui/src/components/environment/EnvironmentManager.tsx', import.meta.url),
  'utf8'
)
const hook = readFileSync(
  new URL('../../../packages/ui/src/hooks/useEnvironment.ts', import.meta.url),
  'utf8'
)

test('renaming a loaded environment invokes native rename with the previous name', () => {
  assert.match(manager, /if \(current && current\.name !== env\.name\)\s*\{\s*await renameEnv\(current\.name, env\)/)
  assert.match(hook, /invoke\('rename_environment', \{ oldName, env \}\)/)
})

test('saving an environment without a name change uses the normal save operation', () => {
  assert.match(manager, /else\s*\{\s*await save\(env\)/)
})
