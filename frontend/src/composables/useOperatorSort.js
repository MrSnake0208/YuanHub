import { computed, ref } from 'vue'

export const sortOptions = [
  { value: 'default', label: '默认' },
  { value: 'rarity', label: '品质' },
  { value: 'level', label: '等级' },
  { value: 'elite', label: '阶级' },
  { value: 'star', label: '星级' },
]
export const mobileSortOptions = sortOptions.flatMap(({ value, label }) => value === 'default'
  ? [{ value, label }]
  : [{ value: `${value}:desc`, label: `${label} · 从高到低` }, { value: `${value}:asc`, label: `${label} · 从低到高` }])

function readSortPreference(storageKey) {
  try {
    const value = JSON.parse(localStorage.getItem(storageKey()))
    if (value && sortOptions.some(option => option.value === value.mode) && ['asc', 'desc'].includes(value.direction)) {
      return { mode: value.mode, direction: value.direction }
    }
  } catch (_) {}
  return { mode: 'default', direction: 'desc' }
}

export function useSortPreference(storageKey) {
  const sort = ref({ mode: 'default', direction: 'desc' })
  const mobileValue = computed(() => sort.value.mode === 'default' ? 'default' : `${sort.value.mode}:${sort.value.direction}`)

  function setSort(value, direction = sort.value.direction) {
    const [mode, selectedDirection = direction] = value.split(':')
    sort.value = { mode, direction: selectedDirection }
    try {
      localStorage.setItem(storageKey(), JSON.stringify(sort.value))
    } catch (_) {}
  }

  function restore() {
    sort.value = readSortPreference(storageKey)
  }

  return { sort, mobileValue, setSort, restore }
}
