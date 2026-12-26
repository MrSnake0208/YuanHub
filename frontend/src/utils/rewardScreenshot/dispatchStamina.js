export function staminaFromHours(hours, feiyun) {
  const cost = hours.with * 9 + hours.without * 10
  return { ...hours, feiyun, value: cost ? String(cost) : '' }
}

// 每次结算按同一时长派遣，飞云只减免所在据点。第三个据点不生成奖励流水。
export function splitDispatchStamina(cost, discount, types, feiyunLocation) {
  if (!types.size || !Number.isInteger(cost) || cost <= 0) return null
  const hours = discount || cost / 10
  const locations = (cost + discount) / (10 * hours)
  if (!Number.isInteger(hours) || hours < 1 || hours > 8 ||
      !Number.isInteger(locations) || locations < types.size || locations > 3) return null
  // 两地有减免但规划没有飞云时，不能凭空指定享受减免的地点。
  if (locations === 2 && feiyunLocation === 'none') return null
  const result = {}
  for (const type of types) {
    const id = type === 'item' ? 'luoyang' : 'shouchun'
    const discounted = discount && (locations === 1 || id === feiyunLocation)
    result[id] = discounted ? { with: hours, without: 0 } : { with: 0, without: hours }
  }
  return result
}

export function inferDispatchStamina(cost, types, feiyunLocation) {
  const candidates = []
  for (let discount = 0; discount <= 8; discount++) {
    const split = splitDispatchStamina(cost, discount, types, feiyunLocation)
    if (split) candidates.push(split)
  }
  return candidates.length === 1 ? candidates[0] : null
}
