import { accountChoices } from '../store/accountChoices.js'
import { auth } from '../store/auth.js'
import { instanceAllows } from './instanceFeatures.js'

// 本人缩权、撤销和核对在途批次无需开启外部访问。
export function allowsTools(action = 'thirdPartyConnections') {
  const info = accountChoices.value
  if (!auth.userInfo?.id || auth.endingSession || info?.owner !== auth.userInfo.id || info.error) return false
  const accepted = info.docs?.enabled === false ||
    (info.state?.restricted === false && Array.isArray(info.state.review) && !info.state.review.includes('tools'))
  return accepted && instanceAllows('thirdPartyConnections') && instanceAllows(action)
}

// 初次读取选择期间保留原入口。新授权、扩权和派发仍须使用 allowsTools。
export function showToolEntry(action = 'thirdPartyConnections') {
  if (accountChoices.value !== null) return allowsTools(action)
  return !!auth.userInfo?.id && !auth.endingSession && instanceAllows('thirdPartyConnections') && instanceAllows(action)
}

export function allowsToolSync() {
  return showToolEntry('syncDownload') && showToolEntry('dataSync')
}
