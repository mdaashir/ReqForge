import assert from 'node:assert/strict'
import test from 'node:test'
import { saveRequestToCollection } from './collectionRequest.ts'

const request = (overrides = {}) => ({
  id: 'editor-id',
  name: 'Edited request',
  method: 'PATCH',
  url: 'https://api.example.test/edited',
  headers: [{ key: 'x-edited', value: 'yes', enabled: true }],
  params: [],
  body: { mode: 'json', content: '{"saved":true}' },
  followRedirects: true,
  verifySSL: true,
  ...overrides,
})

test('saving a selected nested request updates its folder and preserves collection identity', () => {
  const collections = [
    {
      id: 'collection-id',
      name: 'API',
      items: [
        {
          id: 'folder-id',
          name: 'Nested',
          type: 'folder',
          children: [
            {
              id: 'request-id',
              name: 'Original',
              type: 'request',
              method: 'GET',
              url: 'https://api.example.test/original',
              headers: [],
              params: [],
              body: { mode: 'none', content: '' },
              followRedirects: true,
              verifySSL: true,
            },
          ],
        },
      ],
    },
  ]

  const updated = saveRequestToCollection(collections, 'collection-id', 'request-id', request())
  assert.ok(updated)
  assert.equal(updated.collection.id, 'collection-id')
  assert.equal(updated.collection.items[0].id, 'folder-id')

  const savedRequest = updated.collection.items[0].children[0]
  assert.equal(savedRequest.id, 'request-id')
  assert.equal(savedRequest.name, 'Original')
  assert.equal(savedRequest.method, 'PATCH')
  assert.equal(savedRequest.url, 'https://api.example.test/edited')
  assert.deepEqual(savedRequest.headers, [{ key: 'x-edited', value: 'yes', enabled: true }])
  assert.equal(savedRequest.body.content, '{"saved":true}')
  assert.equal(savedRequest.followRedirects, true)
  assert.equal(savedRequest.verifySSL, true)
  assert.equal(collections[0].items[0].children[0].url, 'https://api.example.test/original')
  assert.equal(updated.collection.items[0].children.length, 1)
})

test('saving a nested demo request preserves its nested request wire shape', () => {
  const collections = [
    {
      id: 'collection-id',
      name: 'API',
      items: [
        {
          id: 'folder-id',
          name: 'Nested',
          type: 'folder',
          children: [
            {
              id: 'request-id',
              name: 'Original',
              type: 'request',
              request: request({ id: 'request-id', name: 'Original' }),
            },
          ],
        },
      ],
    },
  ]

  const updated = saveRequestToCollection(collections, 'collection-id', 'request-id', request())
  assert.ok(updated)

  const savedItem = updated.collection.items[0].children[0]
  assert.deepEqual(Object.keys(savedItem).sort(), ['id', 'name', 'request', 'type'])
  assert.equal(savedItem.request.url, 'https://api.example.test/edited')
  assert.equal(savedItem.request.id, 'request-id')
  assert.equal(savedItem.request.name, 'Original')
})

test('unknown request IDs return no updated collection', () => {
  const collection = { id: 'collection-id', name: 'API', items: [] }
  assert.equal(saveRequestToCollection([collection], 'collection-id', 'missing', request()), null)
})
