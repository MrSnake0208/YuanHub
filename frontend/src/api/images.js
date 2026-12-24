import { API_BASE } from './base.js'

function imageVersion(digest) {
  return typeof digest === 'string' && /^(?:[a-f0-9]{16}|[a-f0-9]{64})$/i.test(digest)
    ? digest.slice(0, 16) : ''
}

export function catalogAvatar(entry) {
  const path = entry.avatar
  const version = imageVersion(entry.avatarSha256 || entry.avatar_sha256)
  if (!version || typeof path !== 'string' || !path.startsWith('/avatar/')) return path
  const url = path.split('#', 1)[0]
  if (/[?&]v=/.test(url)) return path
  return url + (url.includes('?') ? '&' : '?') + 'v=' + version + path.slice(url.length)
}

// Web 从站点同源加载密探图片，Android 继续使用远端 API。
export function avatarUrl(path) {
  if (!path) return "";
  if (/^https?:\/\//i.test(path)) return path;
  if (import.meta.env?.MODE !== 'android' && /^\/(?:avatar|portraits?|xinzhi)\//.test(path)) return path;
  return API_BASE + path;
}

export function xinzhiUrl(path) {
  return avatarUrl(path);
}

export function portraitUrl(path) {
  return avatarUrl(path);
}

export function xinzhiIconUrl(operatorId, link, digest) {
  if (!operatorId) return '';
  const version = imageVersion(digest)
  // 回退信息只放在片段中，不改变外链的请求地址。
  if (link) return link.split('#')[0] + '#yh-xinzhi=' + operatorId + (version ? ':' + version : '')
  return xinzhiUrl('/xinzhi/' + encodeURIComponent(operatorId) + '.png' + (version ? '?v=' + version : ''))
}

export function onXinzhiLoad(event) {
  const image = event.currentTarget;
  const src = image.getAttribute('src') || '';
  image.classList.toggle('xinzhi-icon', !src.includes('#yh-') && /\/xinzhi\/char_[A-Za-z0-9_]+\.png(?:[?#]|$)/.test(src));
  image.hidden = false;
}

export function xinzhiFallbackUrl(src) {
  const linked = src.match(/#yh-xinzhi=(char_[A-Za-z0-9_]+)(?::([a-fA-F0-9]{16}))?$/);
  return linked ? xinzhiIconUrl(linked[1], null, linked[2]) : '';
}

// 链接图和静态图已有底框，只有上传文件需要按品质合成。
export function fallbackXinzhiIcon(event) {
  const image = event.currentTarget;
  const src = image.getAttribute('src') || '';
  const fallback = xinzhiFallbackUrl(src);
  if (fallback) {
    image.src = fallback;
    return true;
  }
  const match = src.match(/\/xinzhi\/(char_[A-Za-z0-9_]+)\.png(?:[?#]|$)/);
  if (!match) return false;
  image.classList.remove('xinzhi-icon');
  image.src = (import.meta.env.BASE_URL || '/') + 'inventory-icons/agents/' + match[1] + '.webp';
  return true;
}
