import { test as base, expect } from '@playwright/test'
import { PlaywrightAiFixture } from '@midscene/web/playwright'

export const test = base.extend(PlaywrightAiFixture({
  cache: !/^(false|0)$/i.test(process.env.MIDSCENE_CACHE?.trim() || ''),
}))
export { expect }
