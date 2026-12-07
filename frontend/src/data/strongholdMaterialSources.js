import { computed } from 'vue'
import { itemIdByName } from '../store/itemCatalog.js'
import { cities } from './stronghold.js'

const citiesById = computed(() => {
  const index = new Map()
  for (const city of cities) {
    for (const id of new Set(city.rewards.flat().map(itemIdByName).filter(Boolean))) {
      if (!index.has(id)) index.set(id, [])
      index.get(id).push(city.name)
    }
  }
  return index
})

export function strongholdMaterialCities(id) {
  return citiesById.value.get(id) || []
}
