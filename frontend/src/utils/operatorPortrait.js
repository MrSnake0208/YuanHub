import operatorPortraits from '../data/operatorPortraits.json'
import optimizedPortraits from '../data/optimizedPortraits.json'
import { portraitUrl } from '../api/images.js'

export function resolveOperatorPortrait(operatorId, catalogEntry) {
  const path = catalogEntry?.portrait
  const sha256 = catalogEntry?.portraitSha256 || catalogEntry?.portrait_sha256
  const versioned = path && sha256 && !/[?&]v=/.test(path)
    ? path + (path.includes('?') ? '&' : '?') + 'v=' + sha256.slice(0, 16)
    : path
  // 按摘要匹配，后台替换立绘后不会继续使用旧图。
  const src = path && Object.hasOwn(optimizedPortraits, sha256)
    ? optimizedPortraits[sha256]
    : (path ? portraitUrl(versioned) : operatorPortraits[operatorId] || '')
  // 头像组件还会解析后端地址，统一为绝对 URL 避免重复添加 API 前缀。
  return src && typeof window !== 'undefined' ? new URL(src, window.location.origin).href : src
}
