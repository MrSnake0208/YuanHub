const customMasks = {
  char_039_guojie: '228x366',
  char_041_zhangxiu: '228x366',
  char_052_caiyan: '228x366',
  char_125_zhaoyun: '228x366',
  char_129_zhoutai: '192x192',
  char_130_chenlin: '192x192',
  char_132_shiwei: '192x192',
}

export function hasCustomMask(id, mask) {
  return Boolean(mask && customMasks[id] === mask)
}

export function avatarMask(id, { mask, custom }) {
  const size = mask === '192x192' ? mask : '228x366'
  const name = custom && hasCustomMask(id, size) ? id : size
  const image = 'url("' + import.meta.env.BASE_URL + 'assets/operator-masks/' + name + '.png")'
  return { maskImage: image, WebkitMaskImage: image }
}

export function portraitMask({ feather = 0.18, left = 0, right = 0, clipTop = 0, clipBottom = 0 }) {
  // 分别计算两侧的平滑渐变，窄主体的两段羽化可以相交。
  function edge(direction, inset) {
    const stops = [0, 0.25, 0.5, 0.75, 1].map(t =>
      'rgba(0,0,0,' + t * t * (3 - 2 * t) + ') ' + (inset + feather * t) * 100 + '%')
    return 'linear-gradient(to ' + direction + ', ' + stops.join(', ') + ')'
  }
  const image = edge('right', left) + ', ' + edge('left', right)
  return {
    clipPath: 'inset(' + clipTop * 100 + '% 0 ' + clipBottom * 100 + '% 0)',
    WebkitMaskImage: image, maskImage: image, WebkitMaskComposite: 'source-in', maskComposite: 'intersect',
  }
}

export function defaultCrop(kind) {
  const rect = { x: 0, y: 0, w: 1, h: 1 }
  return kind === 'portrait'
    ? { ...rect, feather: 0.18, left: 0, right: 0, clipTop: 0, clipBottom: 0 }
    : { ...rect, mask: '228x366', custom: false }
}

export function cropError(kind, crop) {
  if (Object.keys(defaultCrop(kind)).some(key => !['mask', 'custom'].includes(key) && !Number.isFinite(crop[key]))) return '请填写完整的裁切数值'
  if (crop.w <= 0 || crop.h <= 0) return '裁切宽度和高度必须大于 0'
  if (kind === 'portrait') {
    if (crop.feather < 0 || crop.feather > 0.5) return '羽化宽度应在 0 到 0.5 之间'
    if (Math.min(crop.left, crop.right, crop.clipTop, crop.clipBottom) < 0 ||
        crop.left + crop.right >= 1 || crop.clipTop + crop.clipBottom >= 1) return '留白不能为负，左右或上下之和需小于 1'
  }
  return ''
}
