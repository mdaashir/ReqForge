import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const app = readFileSync(new URL('./App.tsx', import.meta.url), 'utf8')
const manager = readFileSync(
  new URL(
    '../../../packages/ui/src/components/environment/EnvironmentManager.tsx',
    import.meta.url
  ),
  'utf8'
)

test('desktop exposes the native-persisted environment manager from the selector', () => {
  assert.match(app, /onEditEnvironment=\{\(\) => setEnvironmentManagerOpen\(true\)\}/)
  assert.match(
    app,
    /<EnvironmentManager[\s\S]*?onClose=\{\(\) => setEnvironmentManagerOpen\(false\)\}/
  )
  assert.match(app, /onSave=\{reloadEnvironments\}/)
})

test('environment manager persists create/edit and delete through its Rust-backed hook', () => {
  assert.match(manager, /await save\(env\)/)
  assert.match(manager, /await deleteEnv\(name\)/)
  assert.match(manager, /removeEnvironment,\s*\} = useEnvironmentStore\(\)/)
  assert.match(manager, /removeEnvironment\(deleted\.id\)/)
  assert.match(manager, /await onSave\?\.\(\)/)
})
