import { join } from 'node:path'
import { defineConfig } from '@playwright/test'
import { selectViewports } from './config/pages.mjs'
import {
  ARTIFACT_ROOT, MIDSCENE_RUN_DIR, resolveBaseUrl, resolveBrowserChannel, resolveStorageStatePath,
} from './lib/env.mjs'

// 统一为绝对路径，Playwright worker 及 reporter 使用同一产物目录。
process.env.MIDSCENE_RUN_DIR = MIDSCENE_RUN_DIR

export default defineConfig({
  testDir: './tests',
  timeout: 90_000,
  outputDir: join(ARTIFACT_ROOT, 'test-results'),
  snapshotPathTemplate: join(ARTIFACT_ROOT, 'baselines/{testFilePath}/{projectName}/{arg}{ext}'),
  projects: selectViewports().map(({ name, width, height }) => ({ name, use: { viewport: { width, height } } })),
  use: {
    browserName: 'chromium',
    baseURL: resolveBaseUrl(),
    channel: resolveBrowserChannel(),
    storageState: resolveStorageStatePath() || undefined,
    trace: 'on-first-retry',
  },
  reporter: [
    ['list'],
    ['html', { outputFolder: join(ARTIFACT_ROOT, 'playwright-report'), open: 'never' }],
    ['@midscene/web/playwright-reporter', { type: 'merged', outputFormat: 'single-html' }],
  ],
})
