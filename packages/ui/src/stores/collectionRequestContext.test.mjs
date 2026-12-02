import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const source = readFileSync(new URL('./requestStore.ts', import.meta.url), 'utf8')

test('collection request defaults are stored alongside undo and redo snapshots', () => {
  assert.match(
    source,
    /past: Array<\{ request: Request; collectionDefaults: CollectionRequestDefaults \| null \}>/
  )
  assert.match(
    source,
    /future: Array<\{ request: Request; collectionDefaults: CollectionRequestDefaults \| null \}>/
  )
  assert.match(
    source,
    /request: previous\.request,[\s\S]*?collectionDefaults: previous\.collectionDefaults/
  )
  assert.match(
    source,
    /request: next\.request,[\s\S]*?collectionDefaults: next\.collectionDefaults/
  )
})

test('standalone replacement and reset clear collection defaults', () => {
  assert.match(source, /set\(\{ request, collectionDefaults: null \}\)/)
  assert.match(source, /request: createDefaultRequest\(\),\s*collectionDefaults: null/)
})
