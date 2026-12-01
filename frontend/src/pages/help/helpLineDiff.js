export function helpLineDiff(before, after) {
  const a = before.replace(/\r\n?/g, '\n').split('\n')
  const b = after.replace(/\r\n?/g, '\n').split('\n')
  const rows = []
  let i = 0
  let j = 0
  let added = 0
  let removed = 0
  const keep = () => rows.push({ type: 'same', oldLine: i + 1, newLine: ++j, text: a[i++] })
  const drop = () => { rows.push({ type: 'remove', oldLine: i + 1, text: a[i++] }); removed += 1 }
  const insert = () => { rows.push({ type: 'add', newLine: j + 1, text: b[j++] }); added += 1 }

  while (i < a.length && i < b.length && a[i] === b[i]) keep()
  let aEnd = a.length
  let bEnd = b.length
  while (aEnd > i && bEnd > j && a[aEnd - 1] === b[bEnd - 1]) { aEnd -= 1; bEnd -= 1 }

  const aStart = i
  const bStart = j
  const oldLength = aEnd - aStart
  const newLength = bEnd - bStart
  // shortcut: show a single replacement region for very large edits, use a worker or a sparse diff if fine alignment is needed there.
  if (oldLength && newLength && oldLength * newLength <= 1_000_000) {
    const stride = newLength + 1
    const lcs = new Uint32Array((oldLength + 1) * stride)
    for (let row = oldLength - 1; row >= 0; row--) {
      for (let col = newLength - 1; col >= 0; col--) {
        const index = row * stride + col
        lcs[index] = a[aStart + row] === b[bStart + col]
          ? 1 + lcs[index + stride + 1]
          : Math.max(lcs[index + stride], lcs[index + 1])
      }
    }
    while (i < aEnd && j < bEnd) {
      const index = (i - aStart) * stride + j - bStart
      if (a[i] === b[j]) keep()
      else if (lcs[index + stride] >= lcs[index + 1]) drop()
      else insert()
    }
  }
  while (i < aEnd) drop()
  while (j < bEnd) insert()
  while (i < a.length) keep()
  return { rows, added, removed }
}
