import assert from 'node:assert/strict'
import test from 'node:test'
import {
  mergeCollectionHeaders,
  resolveCollectionDefaults,
  resolveRequestAuth,
} from './collectionDefaults.ts'

const collectionDefaults = {
  auth: { type: 'bearer', config: { token: 'collection-token' } },
  headers: [
    { key: 'Authorization', value: 'Bearer collection-token', enabled: true },
    { key: 'X-Collection', value: 'shared', enabled: true },
    { key: 'X-Disabled', value: 'ignored', enabled: false },
  ],
  variables: [
    { key: 'host', value: 'collection.example.test', enabled: true },
    { key: 'disabled', value: 'ignored', enabled: false },
  ],
}

test('active environment overrides collection variables and disabled values are omitted', () => {
  const defaults = resolveCollectionDefaults(collectionDefaults, undefined, {
    host: 'environment.example.test',
  })

  assert.equal(defaults.variables.host, 'environment.example.test')
  assert.equal(defaults.variables.disabled, undefined)
  assert.deepEqual(
    defaults.headers.map(header => header.key),
    ['Authorization', 'X-Collection']
  )
})

test('collection defaults do not define request timeout, redirect or TLS settings', () => {
  const defaults = resolveCollectionDefaults(collectionDefaults, undefined, {})

  assert.deepEqual(Object.keys(defaults).sort(), ['auth', 'headers', 'variables'])
  assert.equal('timeout' in defaults, false)
  assert.equal('followRedirects' in defaults, false)
  assert.equal('verifySSL' in defaults, false)
})

test('request headers and auth override collection defaults', () => {
  const defaults = resolveCollectionDefaults(collectionDefaults, undefined, {})
  const requestAuth = { type: 'basic', config: { username: 'user', password: 'pass' } }
  const headers = mergeCollectionHeaders(defaults.headers, [
    { key: 'authorization', value: 'Bearer request-token', enabled: true },
  ])

  assert.deepEqual(
    headers.map(header => header.key),
    ['X-Collection', 'authorization']
  )
  assert.deepEqual(resolveRequestAuth({ auth: requestAuth }, defaults), {
    auth_type: 'basic',
    config: { username: 'user', password: 'pass' },
  })
  assert.deepEqual(resolveRequestAuth({ auth: undefined }, defaults), {
    auth_type: 'bearer',
    config: { token: 'collection-token' },
  })
  assert.equal('type' in resolveRequestAuth({ auth: undefined }, defaults), false)
})
