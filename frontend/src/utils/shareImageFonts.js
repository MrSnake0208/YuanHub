const sources = [
  (name, version) => `https://registry.npmmirror.com/@fontsource-variable/${name}/${version}/files/files/`,
  (name, version) => `https://fastly.jsdelivr.net/npm/@fontsource-variable/${name}@${version}/files/`,
  (name, version) => `https://cdn.jsdmirror.com/npm/@fontsource-variable/${name}@${version}/files/`,
]
const FONT_TIMEOUT = 12000
const extraGlyphs = /[稺䵋鵩]/g
const fontError = () => Object.assign(new Error('分享图字体加载失败，请检查网络后重试。'), { code: 'SHARE_FONT' })
let activeStyle
let preferred
let queue = Promise.resolve()

async function loadStyles() {
  const sansExt = new URL('../assets/fonts/SourceHanSansCN-VF-ext.woff2?no-inline', import.meta.url).href
  const [sans, serif, archivo] = await Promise.all([
    import('@fontsource-variable/noto-sans-sc/index.css?raw'),
    import('@fontsource-variable/noto-serif-sc/index.css?raw'),
    import('@fontsource-variable/archivo/index.css?raw'),
  ])
  return source => `
    @font-face {
      font-family: 'YuanHub Sans Ext';
      src: url("${sansExt}") format('woff2');
      font-weight: 100 900;
      unicode-range: U+4D4B,U+7A3A,U+9D69;
    }
    .share-image-fonts {
      --font-b: 'Noto Sans SC Variable', 'YuanHub Sans Ext', sans-serif;
      --font-s: 'Noto Serif SC Variable', 'YuanHub Serif Ext', serif;
      --font-d: 'Archivo Variable', 'Noto Sans SC Variable', 'YuanHub Sans Ext', sans-serif;
      font-family: var(--font-b);
    }
    ${sans.default.replaceAll('./files/', source('noto-sans-sc', '5.3.2'))}
    ${serif.default.replaceAll('./files/', source('noto-serif-sc', '5.3.2'))}
    ${archivo.default.replaceAll('./files/', source('archivo', '5.3.1'))}
  `
}

// 同一张图的数字、正文和姓名各自只请求实际用到的字重和分片。
async function loadText(root, main) {
  const doc = root.ownerDocument
  const groups = new Map()
  function add(family, weight, text) {
    if (!text) return
    const font = `${weight} 16px ${family}`
    groups.set(font, (groups.get(font) || '') + text)
  }
  const walker = doc.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  while (walker.nextNode()) {
    const node = walker.currentNode
    if (!node.data.trim()) continue
    const { fontFamily, fontWeight } = doc.defaultView.getComputedStyle(node.parentElement)
    const weight = fontWeight || '400'
    const serif = fontFamily.includes('Noto Serif SC Variable')
    const extra = node.data.match(extraGlyphs)
    if (extra) add(serif ? '"YuanHub Serif Ext"' : '"YuanHub Sans Ext"', weight, extra.join(''))
    const text = extra ? node.data.replace(extraGlyphs, '').trim() : node.data
    if (fontFamily.includes('Archivo Variable')) {
      add('"Archivo Variable", "Noto Sans SC Variable"', weight, text)
    } else {
      add(serif ? '"Noto Serif SC Variable"' : '"Noto Sans SC Variable"', weight, text)
    }
  }
  // 克隆时解码失败的头像可能被替换为首字，主画布也需要对应分片。
  const documents = doc === main ? [main] : [main, doc]
  const requests = Array.from(groups, ([font, text]) => [font, [...new Set(text)].join('')])
  await Promise.all(documents.map(async target => {
    const matches = await Promise.all(requests.map(([font, chars]) => target.fonts.load(font, chars)))
    // 仅含 emoji 等未覆盖字符的分组允许系统补字，整份文档都未匹配才换源。
    if (matches.length && matches.every(faces => !faces.length)) throw fontError()
  }))
  if (doc !== main) await doc.fonts.ready
}

async function waitFor(promise, signal, timeout) {
  let timer, abort
  try {
    return await Promise.race([promise, new Promise((_, reject) => {
      abort = () => reject(signal.reason)
      if (signal?.aborted) return abort()
      signal?.addEventListener('abort', abort, { once: true })
      if (timeout) timer = setTimeout(() => reject(fontError()), timeout)
    })])
  } catch (error) {
    if (signal?.aborted) throw signal.reason
    if (timeout) throw fontError()
    throw error
  } finally {
    clearTimeout(timer)
    signal?.removeEventListener('abort', abort)
  }
}

async function capture(root, draw, signal) {
  if (signal?.aborted) throw signal.reason
  const styles = await waitFor(loadStyles(), signal, FONT_TIMEOUT)
  const order = preferred ? [preferred, ...sources.filter(source => source !== preferred)] : sources
  const ready = element => waitFor(loadText(element, root.ownerDocument), signal, FONT_TIMEOUT)
  // 配队导出返回后还会读取离屏画布高度，样式随画布一起卸载。
  root.classList.add('share-image-fonts')
  for (const source of order) {
    if (!activeStyle?.isConnected) {
      activeStyle = root.ownerDocument.createElement('style')
      activeStyle.textContent = styles(source)
      root.ownerDocument.head.append(activeStyle)
    }
    try {
      await ready(root)
      const result = await draw(ready)
      preferred = source
      return result
    } catch (error) {
      activeStyle.remove()
      activeStyle = null
      if (signal?.aborted) throw signal.reason
      if (error?.code !== 'SHARE_FONT') throw error
    }
  }
  throw fontError()
}

// 克隆文档测量后，主文档的 canvas 仍要用同一套字体绘制，直到出图结束才能换源。
export function withShareFonts(root, draw, signal) {
  const result = queue.then(() => capture(root, draw, signal))
  queue = result.catch(() => {})
  return signal ? waitFor(result, signal) : result
}

// 保留 head 的样式，但不让克隆的 iframe 再等页面专用的字体服务。
export function ignoreShareImageNode(root, node) {
  if (root.ownerDocument.head.contains(node)) return node.matches('link[href^="https://fonts.loli.net/"]')
  return !node.contains(root) && !root.contains(node)
}
