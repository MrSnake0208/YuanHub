// 弹窗状态管理（Vue reactive 单例，无 pinia）
// ------------------------------------------------------------
// 项目风格的自定义弹窗（alert / confirm / prompt），替代系统/浏览器弹窗。
// 组件：src/components/AppDialog.vue（在 App.vue 只挂载一次，Teleport 到 body）
//
// 页面调用：
//   import { dialog } from '@/utils/dialog.js'
//   await dialog.alert({ title: '提示', message: '...' })
//   const ok = await dialog.confirm({ title, message, type: 'danger', confirmText: '删除' })
//   const name = await dialog.prompt({ title, message, value: '默认值' })
//
// 返回值：
//   alert()  → 恒为 true
//   confirm()→ true 确定 / false 取消
//   choose() → { value, checked }，关闭时 value 为 null
//   prompt() → 输入字符串（trim 后） / null 取消
//
// 可选参数：
//   title / message / type('info'|'danger'|'success') /
//   confirmText / cancelText / placeholder / value / inputLabel / requiredValue / maxLength（prompt 默认 64，null 表示不限）
//   requireInput（prompt 禁止空白提交）/ selectValue（prompt 默认选中初始值）
//   target: { label, meta? }（确认前展示的对象名称和关键数据）
import { reactive } from 'vue'

const state = reactive({
  visible: false,
  mode: 'alert', // 'alert' | 'confirm' | 'choice' | 'prompt'
  type: 'info', // 'info' | 'danger' | 'success'
  title: '',
  message: '',
  target: null,
  confirmText: '',
  cancelText: '',
  placeholder: '',
  inputLabel: '',
  requiredValue: '',
  requireInput: false,
  selectValue: true,
  maxLength: 64,
  choices: [],
  checkboxLabel: '',
  checkboxChecked: false,
  value: '', // 输入框初始值
  input: '' // 输入框实时值
})

let resolveFn = null

function normalize(options) {
  return typeof options === 'string' ? { message: options } : (options || {})
}

function open(opts) {
  // 全局只有一个弹窗；重复路由守卫不能覆盖尚未结算的确认。
  if (resolveFn) return Promise.resolve(cancelResult(opts.mode, Boolean(opts.checkboxChecked)))
  Object.assign(state, {
    mode: opts.mode || 'alert',
    type: opts.type || 'info',
    title: opts.title || '',
    message: opts.message || '',
    target: opts.target || null,
    confirmText: opts.confirmText || (opts.mode === 'alert' ? '知道了' : '确定'),
    cancelText: opts.cancelText || '取消',
    placeholder: opts.placeholder || '',
    inputLabel: opts.inputLabel || '',
    requiredValue: opts.requiredValue != null ? String(opts.requiredValue) : '',
    requireInput: Boolean(opts.requireInput),
    selectValue: opts.selectValue !== false,
    maxLength: opts.maxLength === undefined ? 64 : opts.maxLength,
    choices: Array.isArray(opts.choices) ? opts.choices : [],
    checkboxLabel: opts.checkboxLabel || '',
    checkboxChecked: Boolean(opts.checkboxChecked),
    value: opts.value != null ? String(opts.value) : '',
    input: opts.value != null ? String(opts.value) : ''
  })
  return new Promise(function (resolve) {
    resolveFn = resolve
    state.visible = true
  })
}

// 结果只结算一次；关闭动画期间再次触发视为无操作
function settle(result) {
  state.visible = false
  if (resolveFn) resolveFn(result)
  resolveFn = null
}

function confirm() {
  if (state.mode === 'choice') return settle({ value: null, checked: state.checkboxChecked })
  if (state.mode === 'prompt') return settle(state.input.trim())
  return settle(true)
}

function choose(value) {
  return settle({ value: value, checked: state.checkboxChecked })
}

function cancelResult(mode, checked = false) {
  if (mode === 'alert') return true
  if (mode === 'confirm') return false
  if (mode === 'choice') return { value: null, checked }
  return null
}

function cancel() {
  settle(cancelResult(state.mode, state.checkboxChecked))
}

export const dialog = {
  alert(options) { return open(Object.assign({ mode: 'alert' }, normalize(options))) },
  confirm(options) { return open(Object.assign({ mode: 'confirm' }, normalize(options))) },
  choose(options) { return open(Object.assign({ mode: 'choice' }, normalize(options))) },
  prompt(options) { return open(Object.assign({ mode: 'prompt' }, normalize(options))) },
  // AppDialog 组件专用（勿在页面直接使用）
  _state: state,
  _confirm: confirm,
  _choose: choose,
  _cancel: cancel
}
