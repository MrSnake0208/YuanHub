import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { selectPages, selectViewports } from '../config/pages.mjs'
import { demoEnabled, demoStorageState, ARTIFACT_ROOT, resolveBaseUrl, resolveBrowserChannel, resolveStorageStatePath } from '../lib/env.mjs'
import { renderGallery } from '../lib/gallery.mjs'
import { overflowPixels, settlePage } from '../lib/page.mjs'

const baseUrl = resolveBaseUrl()
const savedState = resolveStorageStatePath()
const pages = selectPages()
const useDemo = demoEnabled && pages.some(item => item.requiresAuth)
const hasAuth = useDemo || savedState
const viewports = selectViewports()
const startedAt = new Date()
const sweepsDir = join(ARTIFACT_ROOT, 'sweeps')
const runDir = join(sweepsDir, startedAt.toISOString().replaceAll(':', '-') + '-' + process.pid)
const fullPage = process.env.FULL_PAGE === '1'
const results = []

function resourcePath(value) {
  const url = new URL(value)
  return url.protocol === 'http:' || url.protocol === 'https:'
    ? url.origin + url.pathname
    : url.protocol
}

async function inspect(context, item, view) {
  const page = await context.newPage()
  const result = {
    id: item.id, viewport: view.name, status: 'passed', issues: [],
    consoleErrors: [], pageErrors: [], httpErrors: [], brokenImages: [],
  }
  page.on('console', message => {
    if (message.type() === 'error' && !/net::ERR_ABORTED\b/.test(message.text())) {
      result.consoleErrors.push(message.text())
    }
  })
  page.on('pageerror', error => result.pageErrors.push(error.message))
  page.on('response', response => {
    if (response.status() >= 400) {
      result.httpErrors.push({ status: response.status(), url: resourcePath(response.url()) })
    }
  })
  try {
    try {
      await page.goto(baseUrl + item.path, { waitUntil: 'domcontentloaded', timeout: 20_000 })
      await settlePage(page)
      result.overflowPixels = await page.evaluate(overflowPixels)
      result.horizontalOverflow = result.overflowPixels > 1
      const metrics = await page.evaluate(() => {
        const content = document.querySelector('main') || document.body
        const brokenImages = [...document.images]
          .filter(img => img.complete && img.naturalWidth === 0 && (img.currentSrc || img.getAttribute('src')))
          .filter(img => img.getClientRects().length && img.checkVisibility({ visibilityProperty: true, opacityProperty: true }))
          .map(img => {
            const url = new URL(img.currentSrc || img.src)
            return ['http:', 'https:'].includes(url.protocol) ? url.origin + url.pathname : url.protocol
          })
        return { visibleTextLength: content?.innerText.trim().length || 0, brokenImages }
      })
      Object.assign(result, metrics)
      result.brokenImageCount = result.brokenImages.length
      result.emptyBody = result.visibleTextLength < 12
      const finalUrl = new URL(page.url())
      result.finalUrl = finalUrl.origin + finalUrl.pathname
      // 也识别功能开关回退到首页、账房等非鉴权页的情况。
      result.redirectedUnexpectedly = result.finalUrl !== baseUrl + item.path
      if (result.horizontalOverflow) result.issues.push(`溢出 +${result.overflowPixels}px`)
      if (result.brokenImageCount) result.issues.push(`裂图 ${result.brokenImageCount}`)
      if (result.emptyBody) result.issues.push('白屏风险')
      if (result.redirectedUnexpectedly) result.issues.push('重定向')
    } catch (error) {
      result.error = error.message
      result.issues.push('页面检查失败')
    }

    try {
      const image = `images/${item.id}-${view.name}.png`
      await page.screenshot({ path: join(runDir, image), animations: 'disabled', fullPage, timeout: 8000 })
      result.image = image
    } catch (error) {
      result.screenshotError = error.message
      result.issues.push('截图失败')
    }
  } finally {
    await page.close()
  }

  if (result.consoleErrors.length) result.issues.push(`Console 报错 ${result.consoleErrors.length}`)
  if (result.pageErrors.length) result.issues.push(`运行异常 ${result.pageErrors.length}`)
  if (result.httpErrors.length) result.issues.push(`HTTP 4xx–5xx · ${result.httpErrors.length}`)
  if (result.issues.length) result.status = 'failed'
  return result
}

mkdirSync(join(runDir, 'images'), { recursive: true, mode: 0o700 })
const browser = pages.some(item => !item.requiresAuth || hasAuth)
  ? await chromium.launch({ channel: resolveBrowserChannel() })
  : null
try {
  for (const view of viewports) {
    const viewport = { width: view.width, height: view.height }
    const storageState = useDemo ? demoStorageState() : savedState || undefined
    const context = await browser?.newContext({ viewport, storageState })
    try {
      for (const item of pages) {
        if (item.requiresAuth && !hasAuth) {
          results.push({ id: item.id, viewport: view.name, status: 'skipped', issues: ['未登录跳过'] })
          continue
        }
        // 登录页使用独立访客会话，避免站点把已登录用户重定向。
        const loginContext = item.id === 'login' && hasAuth ? await browser.newContext({ viewport }) : null
        try {
          results.push(await inspect(loginContext || context, item, view))
        } finally {
          await loginContext?.close()
        }
      }
    } finally {
      await context?.close()
    }
  }
} finally {
  await browser?.close()
}

const summary = {
  baseUrl,
  startedAt: startedAt.toISOString(),
  elapsedMs: Date.now() - startedAt.getTime(),
  total: results.length,
  passed: results.filter(result => result.status === 'passed').length,
  failed: results.filter(result => result.status === 'failed').length,
  skipped: results.filter(result => result.status === 'skipped').length,
  results,
}
const galleryPath = join(runDir, 'gallery.html')
writeFileSync(join(runDir, 'summary.json'), JSON.stringify(summary, null, 2) + '\n', { mode: 0o600 })
writeFileSync(galleryPath, renderGallery(summary, pages, viewports, runDir), { mode: 0o600 })
writeFileSync(join(sweepsDir, 'latest-gallery-path.txt'), galleryPath + '\n', { mode: 0o600 })
console.log(`巡检报告：${galleryPath}`)
