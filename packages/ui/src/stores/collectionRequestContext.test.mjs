import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const source = readFileSync(new URL('./requestStore.ts', import.meta.url), 'utf8')

test('collection request selection atomically stores request and its defaults', () => {
  assert.match(source, /setCollectionRequest: \(request, collectionDefaults\) => \{/)
  assert.match(source, /set\(\{ request, collectionDefaults \}\)/)
})

test('standalone replacement, reset, undo, and redo clear collection defaults', () => {
  assert.match(source, /set\(\{ request, collectionDefaults: null \}\)/)
  assert.match(source, /request: createDefaultRequest\(\),\s*collectionDefaults: null/)
  assert.match(source, /set\(\{ request: previous, collectionDefaults: null, past, future \}\)/)
  assert.match(source, /set\(\{ request: next, collectionDefaults: null, past, future \}\)/)
})
