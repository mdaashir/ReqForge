import { test, expect } from '@playwright/test'

test('the body editor works without contacting any other host', async ({ page, baseURL }) => {
  const appOrigin = new URL(baseURL!).origin
  const external: string[] = []
  await page.context().route('**/*', route => {
    const url = new URL(route.request().url())
    if (url.origin === appOrigin) return route.continue()
    external.push(url.href)
    return route.abort()
  })

  await page.goto('/')
  await page.getByRole('tab', { name: 'Body' }).click()
  await page.getByTestId('body-editor').locator('select').selectOption('json')

  const editor = page.getByTestId('monaco-editor')
  await expect(editor.locator('.view-lines')).toBeVisible({ timeout: 30000 })

  // Syntax errors are underlined by the JSON worker, so this also proves the worker loaded.
  await editor.locator('.view-lines').click()
  await page.keyboard.type('{"name" 1')
  await expect(editor.locator('.squiggly-error').first()).toBeVisible({ timeout: 30000 })

  expect(external).toEqual([])
})
