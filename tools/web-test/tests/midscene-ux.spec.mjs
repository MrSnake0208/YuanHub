import { demoEnabled, demoStorageState, resolveStorageStatePath, hasMidsceneAuthConfig } from '../lib/env.mjs'
import { settlePage } from '../lib/page.mjs'
import { expect, test } from './midscene.fixture.mjs'

const authConfigured = hasMidsceneAuthConfig()
const setupHint = '请复制 .env.example 为 .env，再运行 npm run midscene:login，或配置独立视觉模型。'
if (!authConfigured) console.log(`Midscene 跳过：${setupHint}`)

test.describe('公开页', () => {
  test.use({ storageState: { cookies: [], origins: [] } })
  test.skip(!authConfigured, setupHint)

  test('据点速查的据点筛选与布局', async ({ page, aiAssert }) => {
    await page.goto('/stronghold', { waitUntil: 'domcontentloaded', timeout: 20_000 })
    const picker = page.getByRole('group', { name: '选择据点' })
    const detail = page.locator('#stronghold-city')
    await expect(detail).toBeVisible()
    const original = await detail.innerText()
    // 切换当前查看的据点，只改变页面视图。建筑记录控件会写入数据。
    const anotherCity = picker.locator('button[aria-pressed="false"]').first()
    await anotherCity.click()
    await expect(detail).not.toHaveText(original)
    await expect(picker.getByRole('button', { pressed: true })).toBeVisible()
    await page.evaluate(() => scrollTo(0, 0))
    await settlePage(page)
    await aiAssert('检查据点速查首屏：核心区域和操作入口可见，已选据点易识别。可见文字没有重叠、意外裁切、或伸出视口产生横向溢出。允许其余据点和详情通过纵向滚动查看。')
  })
})

test.describe('登录后', () => {
  test.skip(!authConfigured, setupHint)
  if (demoEnabled) test.use({ storageState: async ({}, use) => use(demoStorageState()) })
  test.skip(!demoEnabled && !resolveStorageStatePath(), '未登录跳过。请先运行 npm run auth:save。')

  test('今日一览的主内容与导航体验', async ({ page, aiAssert }, testInfo) => {
    await page.goto('/', { waitUntil: 'domcontentloaded', timeout: 20_000 })
    // 今日一览也允许部分访客访问，用登录后专属操作确认登录态仍有效。
    await expect(page.getByRole('button', { name: '自定义首页' })).toBeVisible()
    await settlePage(page)

    if (testInfo.project.name === 'desktop') {
      await expect(page.getByRole('complementary', { name: '主要导航' })).toBeVisible()
      await aiAssert('今日一览的侧边导航与主体卡片层次清晰，导航不会遮挡主体，可见文字没有截断、重叠或横向溢出。')
    } else {
      const open = page.getByRole('button', { name: '打开导航' })
      const drawer = page.locator('#mobile-main-nav')
      await open.click()
      await expect(drawer.getByRole('link', { name: '今日一览' })).toBeVisible()
      await aiAssert('导航抽屉已展开，今日一览入口及关闭按钮清楚可辨，抽屉内可见文字没有重叠或被横向裁切。')
      await drawer.getByRole('button', { name: '关闭导航' }).click()
      await expect(drawer).toBeHidden()
      await expect(open).toHaveAttribute('aria-expanded', 'false')
      await aiAssert('导航收起后，今日一览首屏主内容可见，关键入口可辨认，无残留遮罩、文字重叠或横向溢出。')
    }
  })
})

// 带写操作的用例模板。仅在 scripts/agent-test 隔离沙箱中启用，使用专属账号和登录态。
// test('沙箱内保存记录', async ({ page }) => {
//   await page.goto('/目标页面')
//   // 先确认运行目标是已核实的沙箱，准备本用例专属的夹具。
//   // 使用明确的 locator 写入，断言刷新后能读回，并清理本用例创建的记录。
// })
