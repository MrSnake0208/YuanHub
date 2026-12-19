import { API_BASE } from './base.js'

/**
 * 把后端返回的相对资源路径拼成完整 URL。
 * 密探头像的 avatar 字段是相对路径（如 "/avatar/char_xxx.webp"），
 * 这里统一加 API_BASE；已是绝对 URL（如未来 CDN 地址）则原样返回。
 */
export function avatarUrl(path) {
  if (!path) return "";
  if (/^https?:\/\//i.test(path)) return path;
  return API_BASE + path;
}

export function xinzhiUrl(path) {
  return avatarUrl(path);
}

export function portraitUrl(path) {
  return avatarUrl(path);
}

export function xinzhiIconUrl(operatorId, link) {
  if (!operatorId) return '';
  // 片段不随请求发送，同一张图用于多个密探时也能按 ID 回退。
  if (link) return link.split('#')[0] + '#yh-xinzhi=' + operatorId;
  return xinzhiUrl('/xinzhi/' + encodeURIComponent(operatorId) + '.png');
}

export function onXinzhiLoad(event) {
  const image = event.currentTarget;
  const src = image.getAttribute('src') || '';
  image.classList.toggle('xinzhi-icon', !src.includes('#yh-') && /\/xinzhi\/char_[A-Za-z0-9_]+\.png(?:[?#]|$)/.test(src));
  image.hidden = false;
}

// 链接图和静态图已有底框，只有上传文件需要按品质合成。
export function fallbackXinzhiIcon(event) {
  const image = event.currentTarget;
  const src = image.getAttribute('src') || '';
  const linked = src.match(/#yh-xinzhi=(char_[A-Za-z0-9_]+)$/);
  if (linked) {
    image.src = xinzhiIconUrl(linked[1]);
    return true;
  }
  const match = src.match(/\/xinzhi\/(char_[A-Za-z0-9_]+)\.png(?:[?#]|$)/);
  if (!match) return false;
  image.classList.remove('xinzhi-icon');
  image.src = (import.meta.env.BASE_URL || '/') + 'inventory-icons/agents/' + match[1] + '.webp';
  return true;
}
