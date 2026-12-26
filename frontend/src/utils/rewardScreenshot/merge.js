function group(image) {
  const rows = []
  for (const [index, cell] of image.cells.entries()) {
    rows[cell.row] ??= { image: image.index, row: cell.row, cells: [], clipped: cell.clipped }
    rows[cell.row].cells.push({ ...cell, index })
  }
  const base = rows[0]?.cells[0].base ? rows.shift() : null
  return { image, rows, base, full: rows.filter(row => !row.clipped) }
}

function sameCell(a, b) {
  if (a.col !== b.col || a.id !== b.id) return false
  if (a.id) return a.count !== null && a.count === b.count
  if (a.label === null || a.label !== b.label) return false
  const distance = a.signature.reduce((sum, v, i) => sum + Math.abs(v - b.signature[i]), 0)
  return distance / a.signature.length < 25
}

function sameRow(a, b) {
  return a.cells.length === b.cells.length && a.cells.every((c, i) => sameCell(c, b.cells[i]))
}

// 只用完整行证明首尾重叠，固定的基础奖励不能独立作为证据。
function overlap(a, b) {
  if (a.image.kind !== b.image.kind) return 0
  if (a.base && b.base && !a.base.clipped && !b.base.clipped && !sameRow(a.base, b.base)) return 0
  const columns = a.image.kind === 'dispatch' ? 5 : 4
  for (let n = Math.min(a.full.length, b.full.length); n > 0; n--) {
    const tail = a.full.slice(-n)
    const first = tail[0].cells[0]
    const next = b.full[0].cells[0]
    if (first.y / first.r - next.y / next.r < .3) continue
    if (!tail.every((row, i) => row.cells.length === columns && sameRow(row, b.full[i]))) continue
    if (tail.flatMap(row => row.cells).filter(c => c.id).length < 3) continue
    return n
  }
  return 0
}

function join(shots) {
  const links = []
  for (const a of shots) {
    for (const b of shots) {
      if (a === b) continue
      const size = overlap(a, b)
      if (size) links.push({ a, b, size })
    }
  }
  const next = new Map()
  const previous = new Set()
  for (const link of links) {
    const { a, b, size } = link
    if (links.some(other => other !== link && other.size >= size && (other.a === a || other.b === b))) continue
    next.set(a, link)
    previous.add(b)
  }
  const groups = []
  const seen = new Set()
  for (const start of [...shots.filter(s => !previous.has(s)), ...shots]) {
    if (seen.has(start)) continue
    const chain = []
    let current = start
    let offset = 0
    while (!seen.has(current)) {
      seen.add(current)
      chain.push({ ...current, offset })
      const link = next.get(current)
      if (!link) break
      offset += current.full.at(-link.size).row - link.b.full[0].row
      current = link.b
    }
    groups.push(chain)
  }
  return groups
}

function combinedRows(chain) {
  const rows = new Map()
  for (const shot of chain) {
    for (const row of shot.rows) {
      const key = row.row + shot.offset
      const existing = rows.get(key)
      if (!existing || (existing.clipped && !row.clipped)) rows.set(key, row)
    }
  }
  const base = chain.find(s => s.base && !s.base.clipped)?.base || chain.find(s => s.base)?.base
  const ordered = [...rows].sort(([a], [b]) => a - b).map(([, row]) => row)
  if (base) ordered.unshift(base)
  return ordered
}

export function publicImage(image) {
  const { fingerprint, multiWindow, cells, ...info } = image
  return { window: { left: 0, width: image.width }, ...info, cells: cells.map(({ base, signature, label, clipped, ...cell }) => cell) }
}

export function mergeScreenshots(images) {
  const warnings = []
  const unique = new Map()
  const shots = []
  const other = []
  for (const image of images) {
    if (image.multiWindow) warnings.push({ type: 'multi-window', images: [image.index] })
    if (image.status === 'too-small') warnings.push({ type: 'too-small', images: [image.index] })
    const key = [image.width, image.height, image.fingerprint].join('/')
    if (image.status !== 'ok') other.push(image)
    else if (image.fingerprint && unique.has(key)) {
      warnings.push({ type: 'duplicate-image', images: [unique.get(key), image.index] })
      other.push(image)
    } else {
      unique.set(key, image.index)
      shots.push(group(image))
    }
  }
  const groups = join(shots)
  if (new Set(shots.map(s => s.image.kind)).size > 1) {
    warnings.push({ type: 'mixed-kind', images: shots.map(s => s.image.index) })
  }
  const prior = new Map()
  const rows = []
  const entries = new Map()
  const unresolved = []
  const settlements = []
  for (const chain of groups) {
    const { kind, index } = chain[0].image
    const readings = chain.map(shot => shot.image.stamina).filter(Boolean)
    const first = readings[0]
    const stamina = first && readings.every(r => r.cost === first.cost && r.discount === first.discount) ? first : null
    settlements.push({ images: chain.map(shot => shot.image.index), stamina })
    const previous = prior.get(kind)
    if (previous && (!previous.stamina || !stamina || previous.stamina.cost === stamina.cost && previous.stamina.discount === stamina.discount)) {
      warnings.push({ type: 'no-overlap', images: [previous.index, index] })
    }
    prior.set(kind, { index: chain.at(-1).image.index, stamina })
    for (const row of combinedRows(chain)) {
      if (row.clipped) warnings.push({ type: 'clipped-row', images: [row.image] })
      const cells = []
      for (const { image, index, state, entityType, id, name, count } of row.cells) {
        const ref = { image, index }
        cells.push(ref)
        if (state !== 'ok') unresolved.push({ ...ref, state })
        if (!id || state === 'clipped') continue
        if (!entries.has(id)) entries.set(id, { entityType, id, name, count: 0, uncertain: false, cells: [] })
        const entry = entries.get(id)
        entry.cells.push(ref)
        if (count === null) entry.uncertain = true
        else entry.count += count
      }
      rows.push({ image: row.image, row: row.row, cells })
    }
  }
  const ordered = groups.flat().map(shot => shot.image).concat(other)
  return { images: ordered.map(publicImage), settlements, rows, entries: [...entries.values()], unresolved, warnings }
}
