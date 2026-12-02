import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const storeSource = readFileSync(new URL('./historyStore.ts', import.meta.url), 'utf8')
const commandSource = readFileSync(
  new URL('../hooks/useCommandPaletteActions.tsx', import.meta.url),
  'utf8'
)

test('history replay requests the original Rust request by history ID', () => {
  assert.match(storeSource, /invoke<Request>\('replay_history', \{ id \}\)/)
  assert.match(storeSource, /return \{ success: true, request \}/)
})

test('history replay returns an actionable error when Tauri rejects the lookup', () => {
  assert.match(
    storeSource,
    /success: false,\s*error: err instanceof Error \? err\.message : String\(err\)/
  )
})

test('command-palette replay passes the loaded request to its caller', () => {
  assert.match(
    commandSource,
    /if \(replay\.success\)\s*\{\s*params\.onReplayRequest\?\.\(replay\.request\)/
  )
  assert.match(commandSource, /throw new Error\(replay\.error\)/)
})
