export const STAR_QUALITY_LABELS = Object.freeze({ orange: '橙', purple: '紫', blue: '蓝', green: '绿', white: '白' })
export const STAR_QUALITIES = Object.freeze(Object.keys(STAR_QUALITY_LABELS))
export const STAR_DISC_PATHS = Object.freeze(Object.fromEntries(['main', 'support'].map(kind => [kind,
  Object.freeze(Object.fromEntries(STAR_QUALITIES.map(quality => [quality, '/assets/star-discs/' + kind + '-' + quality + '.webp'])))
])))
export const starDiscPath = (kind, quality) => STAR_DISC_PATHS[kind]?.[quality] || ''

// Visible left tangent of each exported disc on the 512px WebP (alpha > 96).
const discLeft = { main: { orange: 41, purple: 38, blue: 54, green: 43, white: 62 }, support: { orange: 42, purple: 49, blue: 55, green: 70, white: 54 } }
export const starDiscLeftInset = ({ kind, quality }) => (discLeft[kind]?.[quality] ?? 0) / 512

// Visible disc bottoms measured on the 1254px source images (alpha > 96).
const discBottom = { main: { orange: 1131, purple: 1136, blue: 1116, green: 1127, white: 1104 }, support: { orange: 1142, purple: 1111, blue: 1118, green: 1082, white: 1104 } }
export const starDiscBottomInset = ({ kind, quality }) => starDiscPath(kind, quality) ? (1254 - discBottom[kind][quality]) / 1254 : 0
