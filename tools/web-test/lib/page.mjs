export async function settlePage(page) {
  await page.waitForLoadState('networkidle', { timeout: 2500 }).catch(error => {
    if (error.name !== 'TimeoutError') throw error
  })
  await page.waitForFunction(async () => {
    await document.fonts.ready
    return true
  }, undefined, {
    timeout: 3000,
  }).catch(error => {
    if (error.name !== 'TimeoutError') throw error
  })
  // 给异步布局留出短暂的稳定时间。
  await page.waitForTimeout(300)
}

export function overflowPixels() {
  return Math.max(0, document.documentElement.scrollWidth - innerWidth)
}
