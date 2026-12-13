import { expect, test } from '@playwright/test'
import { selectPages } from '../config/pages.mjs'
import { demoEnabled, demoStorageState, resolveStorageStatePath } from '../lib/env.mjs'
import { overflowPixels, settlePage } from '../lib/page.mjs'

const storageState = demoEnabled || resolveStorageStatePath()

for (const item of selectPages()) {
  test.describe(item.label, () => {
    if (item.id === 'login') test.use({ storageState: { cookies: [], origins: [] } })
    if (demoEnabled && item.requiresAuth) test.use({ storageState: async ({}, use) => use(demoStorageState()) })
    test.skip(item.requiresAuth && !storageState, '未登录跳过。请先运行 npm run auth:save。')

    test('首屏视觉回归', async ({ page, baseURL }) => {
      const pageErrors = []
      page.on('pageerror', error => pageErrors.push(error.message))
      await page.goto(item.path, { waitUntil: 'domcontentloaded', timeout: 20_000 })
      await settlePage(page)
      const finalUrl = new URL(page.url())
      expect(finalUrl.origin + finalUrl.pathname, '确认截图来自目标路由').toBe(baseURL + item.path)
      expect(await page.evaluate(overflowPixels), '页面横向溢出像素').toBeLessThanOrEqual(1)
      expect(pageErrors, '截图前页面未捕获异常').toEqual([])
      await expect(page).toHaveScreenshot(`${item.id}.png`, {
        animations: 'disabled',
        maxDiffPixelRatio: 0.01,
        mask: (item.maskSelectors || []).map(selector => page.locator(selector)),
      })
      expect(pageErrors, '页面未捕获异常').toEqual([])
    })
  })
}
