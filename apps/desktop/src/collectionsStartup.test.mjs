import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const source = readFileSync(new URL('./App.tsx', import.meta.url), 'utf8')

test('a successful empty persisted collection list replaces startup demo collections', () => {
  assert.match(source, /const loaded = await invoke<Collection\[]>\('list_collections'\)/)
  assert.match(source, /setCollections\(loaded \?\? \[\]\)/)
  assert.doesNotMatch(source, /if \(loaded && loaded\.length > 0\)\s*\{\s*setCollections\(loaded\)/)
})

test('a collection load failure keeps the local demo fallback visible', () => {
  assert.match(source, /useState<Collection\[]>\(mockCollections\)/)
  assert.match(
    source,
    /catch \(err\) \{\s*console\.warn\('Could not load collections from Tauri, using default collections:/
  )
})
