import { readFileSync } from 'node:fs'
import { join } from 'node:path'

// 页面及 Console 内容作为纯文本输出，避免报告执行来自被测站点的 HTML。
function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, char => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  })[char])
}

function card(item, view, result, runDir) {
  const title = escapeHtml(`${item.label} · ${view.label}`)
  const image = result.image ? readFileSync(join(runDir, result.image)).toString('base64') : null
  const badges = result.issues.length ? result.issues : ['通过']
  return `<article class="card" data-status="${result.status}">
    <h3>${escapeHtml(view.label)}</h3>
    ${image ? `<button class="preview" type="button" aria-label="放大 ${title}">
      <img src="data:image/png;base64,${image}" alt="${title}" loading="lazy">
    </button>` : ''}
    <div class="badges">${badges.map(label => `<span>${escapeHtml(label)}</span>`).join('')}</div>
    ${result.status === 'failed' ? `<details><summary>查看详情</summary>
      <pre>${escapeHtml(JSON.stringify(result, null, 2))}</pre>
    </details>` : ''}
  </article>`
}

export function renderGallery(summary, pages, viewports, runDir) {
  const stats = [
    ['总计', summary.total], ['通过', summary.passed], ['异常', summary.failed],
    ['跳过', summary.skipped], ['耗时', `${(summary.elapsedMs / 1000).toFixed(1)} 秒`],
  ]
  return `<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>YuanHub 视觉巡检</title>
<style>
:root { color-scheme: dark; font: 16px system-ui,sans-serif; background: #17191c; color: #edf0f2 }
* { box-sizing: border-box }
body { max-width: 1360px; margin: auto; padding: 24px max(16px, env(safe-area-inset-right)) 48px max(16px, env(safe-area-inset-left)) }
h1 { margin: 0; font-size: clamp(1.65rem, 4vw, 2.4rem) }
h2 { margin: 0 0 12px; font-size: 1.2rem }
h3 { margin: 0; padding: 12px; font-size: .9rem }
small, dt, .target { color: #bac2cd; overflow-wrap: anywhere }
code { font-size: .85em }
dl { display: grid; grid-template-columns: repeat(auto-fit,minmax(90px,1fr)); gap: 12px; margin: 20px 0 }
dl div, .card { min-width: 0; border: 1px solid #3b4149; background: #22262b; border-radius: 10px }
dl div { padding: 12px }
dd { margin: 3px 0 0; font-size: 1.2rem; font-weight: 650 }
fieldset { margin: 0 0 20px; border: 0; padding: 0; display: flex; gap: 12px }
label { display: inline-flex; align-items: center; gap: 6px; min-height: 44px; cursor: pointer }
section { margin-block: 24px }
.grid { display: grid; grid-template-columns: repeat(var(--columns),minmax(0,1fr)); gap: 12px }
.preview { cursor: zoom-in; padding: 0; margin: 0; border: 0; display: block; width: 100%; background: #17191c }
.preview img { display: block; width: 100%; height: clamp(170px, 26vw, 280px); object-fit: contain; object-position: top center }
.badges { display: flex; flex-wrap: wrap; gap: 6px; padding: 12px }
.badges span { color: #184d3d; background: #d5ebdf; border-radius: 5px; padding: 3px 7px; font-size: .8rem }
[data-status="failed"] .badges span { color: #752c25; background: #f4d9d5 }
[data-status="skipped"] .badges span { color: #403f39; background: #dddcd6 }
details { padding: 0 12px 12px }
summary { cursor: pointer; width: fit-content; min-height: 44px; align-content: center }
pre { white-space: pre-wrap; overflow-wrap: anywhere; font-size: .8rem }
:focus-visible { outline: 2px solid #b5dbff; outline-offset: 2px }
dialog { max-width: 94vw; max-height: 92dvh; padding: 12px; border: 1px solid #3b4149; border-radius: 10px; background: #22262b }
dialog::backdrop { background: rgba(0,0,0,.8) }
dialog form { margin-bottom: 8px }
dialog button { min-height: 44px; padding-inline: 12px; cursor: pointer }
dialog img { display: block; max-width: 100%; height: auto }
@media (max-width: 767px) { .grid { grid-template-columns: 1fr } }
</style>
</head>
<body>
<header>
  <h1>YuanHub 视觉巡检</h1>
  <p class="target">目标地址 <code>${escapeHtml(summary.baseUrl)}</code></p>
  <dl>${stats.map(([label, value]) => `<div><dt>${label}</dt><dd>${value}</dd></div>`).join('')}</dl>
</header>
<fieldset aria-label="筛选结果">
  <label><input name="filter" type="radio" value="all" checked>全部</label>
  <label><input name="filter" type="radio" value="failed">仅看异常</label>
</fieldset>
<p id="empty" hidden role="status">没有异常。</p>
<main style="--columns:${viewports.length}">
${pages.map(item => `<section>
  <h2>${escapeHtml(item.label)} <small><code>${escapeHtml(item.path)}</code></small></h2>
  <div class="grid">${viewports.map(view => card(item, view,
    summary.results.find(result => result.id === item.id && result.viewport === view.name), runDir)).join('')}</div>
</section>`).join('')}
</main>
<dialog aria-label="截图预览">
  <form method="dialog"><button autofocus>关闭预览</button></form>
  <img alt="">
</dialog>
<script>
const dialog = document.querySelector('dialog')
const enlarged = dialog.querySelector('img')
document.querySelectorAll('.preview').forEach(button => button.addEventListener('click', () => {
  const thumbnail = button.querySelector('img')
  enlarged.src = thumbnail.src
  enlarged.alt = thumbnail.alt
  dialog.showModal()
}))
dialog.addEventListener('close', () => enlarged.removeAttribute('src'))
document.querySelector('fieldset').addEventListener('change', event => {
  const onlyFailed = event.target.value === 'failed'
  for (const card of document.querySelectorAll('.card')) {
    card.hidden = onlyFailed && card.dataset.status !== 'failed'
  }
  for (const section of document.querySelectorAll('main section')) {
    section.hidden = !section.querySelector('.card:not([hidden])')
  }
  document.getElementById('empty').hidden = !onlyFailed || ${summary.failed} > 0
})
</script>
</body>
</html>`
}
