#!/usr/bin/env node
/**
 * Render the YuanHub release announcement card to a PNG.
 *
 *   node render.mjs --changelog CHANGELOG.md --version 0.6.0 --site-url https://example.com --out card.png
 *   node render.mjs --dry-run
 *
 * The changelog is parsed by `python3 -m scripts.changelog json`, so the card and the
 * archiver always share a single set of parsing rules.
 */
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import process from 'node:process'

const HERE = dirname(fileURLToPath(import.meta.url))
const ROOT = resolve(HERE, '../..')
const TEMPLATE = resolve(HERE, 'template.html')
const SAMPLE_OUT = resolve(ROOT, '.dev/release-card/sample.png')

const SAMPLE = {
  version: '0.0.0-sample',
  prerelease: false,
  date: '2026-01-01',
  siteUrl: 'https://hub.example.com',
  sections: [
    {
      key: 'new',
      label: '新功能',
      items: [
        { module: '示例模块', text: '这是一条用于本地预览卡片样式的示例条目，不会写入任何真实日志。', users: ['example-user'] },
        { module: '', text: '没有模块名的条目会用整行宽度显示，方便检查长描述的换行与断句效果。', users: [] },
      ],
    },
    {
      key: 'opt',
      label: '优化',
      items: [
        { module: '示例模块', text: '统计时段新增今日与昨日，单日查看时隐藏走势图并显示对比基准。', users: ['example-user'] },
        { module: '示例模块', text: '较长的条目会先在冒号处断句补句号：像这样一句说明已经超过四十六个字的情况就会走这条规则。', users: ['example-user'] },
      ],
    },
    {
      key: 'fix',
      label: '问题修复',
      items: [
        { module: '示例模块', text: '修复选中态与强调文字对比度过低、看不清当前选项的问题。', users: ['example-user', 'example-contributor'] },
        { module: '示例模块', text: '修复单选框样式不统一的问题。', users: [] },
      ],
    },
    {
      key: 'doc',
      label: '文档',
      items: [
        { module: '', text: '补充更新日志撰写与发版说明。', users: ['example-contributor'] },
      ],
    },
  ],
}

function parseArgs(argv) {
  const args = { changelog: resolve(ROOT, 'CHANGELOG.md'), version: 'Unreleased', siteUrl: '', out: '' }
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i]
    if (arg === '--dry-run') args.dryRun = true
    else if (arg === '--changelog') args.changelog = resolve(argv[++i])
    else if (arg === '--version') args.version = argv[++i]
    else if (arg === '--site-url') args.siteUrl = argv[++i]
    else if (arg === '--out') args.out = resolve(argv[++i])
    else throw new Error(`未知参数: ${arg}`)
  }
  return args
}

function readChangelog(changelog, version) {
  const stdout = execFileSync('python3', ['-m', 'scripts.changelog', '--path', changelog, 'json', version], {
    cwd: ROOT,
    encoding: 'utf8',
  })
  return JSON.parse(stdout)
}

function releaseFrom(block, siteUrl) {
  return {
    version: block.version,
    prerelease: block.version !== 'Unreleased' && block.version.includes('-'),
    date: block.date || new Date().toISOString().slice(0, 10),
    siteUrl,
    sections: block.sections,
  }
}

function countItems(release) {
  return (release.sections || []).reduce((total, section) => total + section.items.length, 0)
}

async function main() {
  const args = parseArgs(process.argv.slice(2))
  const dryRun = Boolean(args.dryRun)
  const siteUrl = args.siteUrl || 'https://hub.example.com'
  const out = dryRun ? SAMPLE_OUT : args.out || resolve(ROOT, '.dev/release-card/release-card.png')
  const version = dryRun ? 'Unreleased' : args.version

  let release
  try {
    release = releaseFrom(readChangelog(args.changelog, version), siteUrl)
  } catch (error) {
    if (!dryRun) throw new Error(`读取 CHANGELOG 失败: ${error.message}`)
    console.warn(`changelog 不可读，使用样例数据: ${error.message}`)
    release = SAMPLE
  }
  if (!countItems(release)) {
    if (!dryRun) throw new Error(`CHANGELOG 的 [${version}] 区块没有条目`)
    console.warn('Unreleased 没有条目，使用样例数据')
    release = SAMPLE
  }

  const { chromium } = await import('playwright')
  const channel = process.env.RELEASE_CARD_CHANNEL === 'chrome' ? 'chrome' : undefined
  const browser = await chromium.launch(channel ? { channel } : {})
  try {
    const context = await browser.newContext({
      viewport: { width: 600, height: 1200 },
      deviceScaleFactor: 2,
    })
    const page = await context.newPage()
    await page.goto(pathToFileURL(TEMPLATE).href, { waitUntil: 'load' })
    await page.evaluate(data => {
      window.__RELEASE__ = data
      window.__renderRelease()
    }, release)
    await page.waitForSelector('#stage[data-ready="1"]')
    await page.evaluate(() => document.fonts.ready.then(() => true))
    mkdirSync(dirname(out), { recursive: true })
    await page.locator('#stage').screenshot({ path: out, omitBackground: true })
  } finally {
    await browser.close()
  }
  console.log(`release card: v${release.version} -> ${out}`)
}

main().catch(error => {
  console.error(error.message || error)
  process.exit(1)
})
