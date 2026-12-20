function install(target, name, value) {
  if (typeof target[name] !== 'function') {
    Object.defineProperty(target, name, { value, writable: true, configurable: true })
  }
}

install(Object, 'hasOwn', (object, key) => Object.prototype.hasOwnProperty.call(object, key))

function lengthOf(value) {
  return Math.min(Number.MAX_SAFE_INTEGER, Math.max(0, Math.trunc(+value.length) || 0))
}

function at(index) {
  const length = lengthOf(this)
  const offset = Math.trunc(+index) || 0
  const position = offset < 0 ? length + offset : offset
  return position < 0 || position >= length ? undefined : this[position]
}

install(Array.prototype, 'at', at)
install(String.prototype, 'at', function (index) {
  if (this == null) throw new TypeError('String.prototype.at')
  return at.call(String(this), index)
})

for (const name of ['findLast', 'findLastIndex']) {
  install(Array.prototype, name, function (predicate, thisArg) {
    if (this == null || typeof predicate !== 'function') throw new TypeError(name)
    const array = Object(this)
    for (let i = lengthOf(array) - 1; i >= 0; i--) {
      const value = array[i]
      if (predicate.call(thisArg, value, i, array)) return name === 'findLast' ? value : i
    }
    return name === 'findLast' ? undefined : -1
  })
}

install(String.prototype, 'replaceAll', function (search, replacement) {
  if (this == null) throw new TypeError('String.prototype.replaceAll')
  if (Object.prototype.toString.call(search) === '[object RegExp]') {
    if (!search.global) throw new TypeError('replaceAll requires a global RegExp')
    return String(this).replace(search, replacement)
  }
  // 委托 replace 处理函数回调、空串与 $& 等替换模式。
  const literal = String(search).replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return String(this).replace(new RegExp(literal, 'g'), replacement)
})

// 仅克隆目录与草稿数据，不向全局声明完整的 structuredClone 支持。
export function cloneData(value) {
  if (typeof structuredClone === 'function') {
    try { return structuredClone(value) } catch { /* 响应式普通对象按字段复制。 */ }
  }
  const seen = new Map()
  function clone(item) {
    if (item === null || typeof item !== 'object') return item
    if (seen.has(item)) return seen.get(item)
    if (item instanceof Date) return new Date(item.getTime())
    const copy = Array.isArray(item) ? new Array(item.length) : {}
    seen.set(item, copy)
    for (const key of Object.keys(item)) {
      Object.defineProperty(copy, key, { value: clone(item[key]), enumerable: true, writable: true, configurable: true })
    }
    return copy
  }
  return clone(value)
}
