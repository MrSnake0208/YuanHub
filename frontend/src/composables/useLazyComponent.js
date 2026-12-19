import { defineAsyncComponent, h, ref, shallowRef } from 'vue'

// 限制单次等待。超时后不再接收这次导入的结果，重试不会挂载两个实例。
async function loadWithTimeout(loader) {
  let timer
  try {
    return await Promise.race([
      loader(),
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error('组件加载超时')), 15000)
      })
    ])
  } finally {
    clearTimeout(timer)
  }
}

// 需要在调用公开方法前等到真实组件就绪的入口，共享模块和进行中的请求。
export function useLazyComponent(loader) {
  const component = shallowRef(null)
  const failed = ref(false)
  let pending
  function load() {
    if (component.value) return Promise.resolve(component.value)
    if (pending) return pending
    failed.value = false
    pending = loadWithTimeout(loader)
      .then(module => (component.value = module.default))
      .catch(() => {
        failed.value = true
        return null
      })
      .finally(() => { pending = null })
    return pending
  }
  return { component, failed, load }
}

// 由模板控制挂载的入口只在 v-if 成立时加载，重试只替换失败的异步组件。
export function useRetryableComponent(loader, label, { rows = 4, beforeRetry } = {}) {
  const component = shallowRef(createComponent())
  function createComponent() {
    return defineAsyncComponent({
      loader: () => loadWithTimeout(loader),
      delay: 0,
      loadingComponent: {
        inheritAttrs: false,
        // Vue 会把异步组件的模板 ref 也转给加载占位，不能把它当作已挂载的表单。
        setup(_, { expose }) { expose({ isLoadingPlaceholder: true }) },
        render: () => h('div', [
          h('span', { class: 'sr-only skeleton-status', role: 'status' }, '正在加载' + label + '…'),
          h('div', { class: 'skeleton-form', 'aria-hidden': 'true' },
            Array.from({ length: rows }, () => h('div', { class: 'skeleton-fill' })))
        ])
      },
      errorComponent: () => h('p', { class: 'action-feedback', role: 'alert' }, [
        label + '加载失败。',
        h('button', {
          type: 'button', class: 'btn ghost',
          onClickOnce() {
            beforeRetry?.()
            component.value = createComponent()
          }
        }, '重试')
      ])
    })
  }
  return component
}
