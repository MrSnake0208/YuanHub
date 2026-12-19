import { STAR_QUALITIES } from '../data/starDiscs.js'
import { compareSharedStars } from './starShare.js'

export const STAR_IMAGE_GEOMETRY = Object.freeze({
  height: 1920, padding: 40, inlinePadding: 28, header: 122, headerGap: 12,
  columns: 5, heading: 38, firstHeadingGap: 10, sectionGap: 14, rowGap: 8, columnGap: 8, disc: 198,
  detailRow: 222, groupRow: 186, tableHeader: 56, tableRow: 64,
})

function imageSections(stones, grouped, sort) {
  const sections = new Map()
  for (const stone of stones) {
    const key = grouped ? JSON.stringify([stone.kind, stone.name]) : sort === 'level' ? 'all' : stone.kind
    if (!sections.has(key)) {
      const category = stone.kind === 'main' ? '主星' : '辅星'
      sections.set(key, { key, title: grouped ? stone.name : sort === 'level' ? '' : category, rows: [] })
    }
    sections.get(key).rows.push(stone)
  }
  return [...sections.values()].map(section => ({ ...section, count: section.rows.length }))
}

function gridPages(sections, grouped, available) {
  const { columns, sectionGap, heading, firstHeadingGap, rowGap, disc, detailRow, groupRow } = STAR_IMAGE_GEOMETRY
  const rowHeight = grouped ? groupRow : detailRow
  const bottomPadding = grouped ? disc - groupRow : 0
  const bodyHeight = available - (sections[0]?.title ? firstHeadingGap : 0)
  const pages = []
  let page = []
  let used = 0
  for (const section of sections) {
    const fixedSectionHeight = (section.title ? heading : 0) + bottomPadding
    let fragment
    for (let offset = 0; offset < section.count; offset += columns) {
      const extra = fragment ? rowGap : (page.length ? sectionGap : 0) + fixedSectionHeight
      if (used + extra + rowHeight > bodyHeight) {
        pages.push({ sections: page })
        page = []
        used = 0
        fragment = undefined
      }
      if (!fragment) {
        used += (page.length ? sectionGap : 0) + fixedSectionHeight
        fragment = { ...section, rows: [] }
        page.push(fragment)
      } else {
        used += rowGap
      }
      fragment.rows.push(...section.rows.slice(offset, offset + columns))
      used += rowHeight
    }
  }
  if (page.length) pages.push({ sections: page })
  return pages
}

function tableGroups(sections) {
  return sections.map(section => {
    const qualityCounts = new Map()
    for (const { quality } of section.rows) {
      qualityCounts.set(quality, (qualityCounts.get(quality) ?? 0) + 1)
    }
    const qualities = STAR_QUALITIES.flatMap(quality => qualityCounts.has(quality)
      ? [{ quality, count: qualityCounts.get(quality) }] : [])
    const { name, kind } = section.rows[0]
    return { key: section.key, name, kind, count: section.count, qualities }
  })
}

export function starBagImagePages(entries, { display, grouped, sort, full = false }) {
  if (!entries.length) return []
  const order = grouped ? 'name' : sort
  const ordered = [...entries].sort((a, b) => compareSharedStars(a, b, order))
  const sections = imageSections(ordered, grouped, order)
  const { height, padding, header, headerGap, tableHeader, tableRow } = STAR_IMAGE_GEOMETRY
  const available = height - 2 * padding - header - headerGap
  if (display !== 'table') {
    const pages = full ? [{ sections }] : gridPages(sections, grouped, available)
    return pages.map(page => ({
      ...page, count: page.sections.reduce((sum, section) => sum + section.rows.length, 0),
    }))
  }
  const rows = grouped ? tableGroups(sections) : ordered
  if (full) return [{ rows, count: entries.length }]
  const size = Math.floor((available - tableHeader) / tableRow)
  const pages = []
  for (let offset = 0; offset < rows.length; offset += size) {
    const pageRows = rows.slice(offset, offset + size)
    pages.push({ rows: pageRows, count: grouped ? pageRows.reduce((sum, row) => sum + row.count, 0) : pageRows.length })
  }
  return pages
}
