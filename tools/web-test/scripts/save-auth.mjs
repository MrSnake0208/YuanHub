import { chmodSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { stdin, stdout } from 'node:process'
import { createInterface } from 'node:readline/promises'
import { chromium } from '@playwright/test'
import { ARTIFACT_ROOT, AUTH_STATE_PATH, resolveBaseUrl, resolveBrowserChannel } from '../lib/env.mjs'

async function saveAuth() {
  if (!stdin.isTTY) throw new Error('请在交互式终端运行 npm run auth:save')
  const baseUrl = resolveBaseUrl()
  const browser = await chromium.launch({ channel: resolveBrowserChannel(), headless: false })
  const terminal = createInterface({ input: stdin, output: stdout })
  try {
    const context = await browser.newContext()
    const page = await context.newPage()
    await page.goto(`${baseUrl}/login`)
    await terminal.question('请在打开的浏览器完成登录，按需切换目标游戏并通过 Beta 校验，然后回到终端按回车保存。\n')

    mkdirSync(ARTIFACT_ROOT, { recursive: true, mode: 0o700 })
    // 先在私有目录写入，再原子替换，避免短暂暴露凭据或留下半份文件。
    const tempDir = mkdtempSync(join(ARTIFACT_ROOT, 'auth-'))
    try {
      const tempPath = join(tempDir, 'state.json')
      await context.storageState({ path: tempPath })
      chmodSync(tempPath, 0o600)
      renameSync(tempPath, AUTH_STATE_PATH)
    } finally {
      rmSync(tempDir, { recursive: true, force: true })
    }
    console.log(`登录态已保存到 ${AUTH_STATE_PATH}`)
  } finally {
    terminal.close()
    await browser.close()
  }
}

try {
  await saveAuth()
} catch {
  // Playwright 的异常可能带有页面 URL，避免输出授权查询参数。
  console.error('保存登录态失败。请检查交互式终端、浏览器、前端地址及产物目录写入权限。')
  process.exitCode = 1
}
