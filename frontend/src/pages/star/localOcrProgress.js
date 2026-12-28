// The embed's progress panel reports completion after the OCR result is saved.
const retiredCopy = '图片识别在本机完成；MaaYuan 截图从临时服务器读取。'
const localCopy = '图片识别在本机完成；手动截图由浏览器读取。'
const savingStatus = '正在保存识别结果'
const savedStatus = '识别结果已保存'

export function observeLocalOcrProgress(root, onSaved) {
  if (!root) return null
  let previousStatus
  const update = () => {
    const panel = root.querySelector('#import-progress-panel')
    for (const note of panel?.querySelectorAll(':scope > small:not(.import-error)') ?? []) {
      if (note.textContent === retiredCopy) note.textContent = localCopy
    }
    const status = panel?.querySelector('header h2')?.textContent.trim()
    const justSaved = previousStatus === savingStatus && status === savedStatus
    previousStatus = status
    if (justSaved) onSaved?.()
  }
  const observer = new MutationObserver(update)
  observer.observe(root, { childList: true, subtree: true, characterData: true })
  update()
  return observer
}
