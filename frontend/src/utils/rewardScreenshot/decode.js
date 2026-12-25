export function withinLimit(width, height) {
  return width > 0 && height > 0 && Math.max(width, height) <= 4096 && width * height <= 12_000_000 && height <= width * 4
}

// 在解码常见截图前拦住过大的像素缓冲区。
export async function checkDimensions(file) {
  const view = new DataView(await file.slice(0, 65536).arrayBuffer())
  if (view.byteLength < 24) return false
  if (view.getUint32(0) === 0x89504e47) return withinLimit(view.getUint32(16), view.getUint32(20))
  if (view.getUint16(0) === 0xffd8) {
    for (let p = 2; p + 9 < view.byteLength && view.getUint8(p) === 255;) {
      const marker = view.getUint8(p + 1)
      if (marker >= 0xc0 && marker <= 0xc3) return withinLimit(view.getUint16(p + 7), view.getUint16(p + 5))
      p += 2 + view.getUint16(p + 2)
    }
  }
  return true
}

export function readPixels(canvas, source, width, height) {
  try {
    const ctx = canvas.getContext('2d')
    ctx.drawImage(source, 0, 0)
    return ctx.getImageData(0, 0, width, height).data
  } finally {
    canvas.width = canvas.height = 0
  }
}
