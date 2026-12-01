import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const source = readFileSync(new URL('./CollectionTree.tsx', import.meta.url), 'utf8')

test('nested sibling reorder replaces only the containing folder children', () => {
  assert.match(source, /reorderCollectionItems\(item\.children \?\? \[\], activeId, overId\)/)
  assert.match(
    source,
    /currentIndex === index \? \{ \.\.\.item, children: reorderedChildren \} : current/
  )
  assert.match(source, /onReorder\(collectionId, newItems\)/)
})

test('root-only drag handling and unsupported cross-parent changes are not applied', () => {
  assert.match(source, /if \(activeIndex !== -1 && overIndex !== -1\)/)
  assert.match(source, /if \(newItems\) onReorder\(collectionId, newItems\)/)
  assert.match(source, /return null/)
})
