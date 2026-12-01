import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const source = readFileSync(new URL('./index.ts', import.meta.url), 'utf8')

test('collection request lookup recurses through folders', () => {
  assert.match(source, /findCollectionRequest\(item\.children \?\? \[\], requestId\)/)
})

test('collection request lookup normalizes flattened and nested wire shapes', () => {
  assert.match(
    source,
    /const \{ request: nestedRequest, type: _type, \.\.\.flattenedRequest \} = item/
  )
  assert.match(source, /\.\.\.flattenedRequest,\s*\.\.\.nestedRequest/)
  assert.match(source, /id: nestedRequest\?\.id \?\? item\.id/)
  assert.match(source, /name: nestedRequest\?\.name \?\? item\.name/)
  assert.match(source, /method: nestedRequest\?\.method \?\? item\.method \?\? 'GET'/)
  assert.match(
    source,
    /body: nestedRequest\?\.body \?\? item\.body \?\? \{ mode: 'none', content: '' \}/
  )
})

test('desktop request selection uses recursive lookup rather than only top-level items', () => {
  const app = readFileSync(new URL('../../../../apps/desktop/src/App.tsx', import.meta.url), 'utf8')
  assert.match(app, /findCollectionRequest\(collection\.items, requestId\)/)
  assert.doesNotMatch(app, /collection\?\.items\.find\(\(i\) => i\.id === requestId\)/)
})
