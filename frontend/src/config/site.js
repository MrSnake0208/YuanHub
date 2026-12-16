// 部署选择对应的公开站点。未注入时保留原站的标题与页面布局。
export const site = typeof __YUANHUB_SITE__ === 'undefined' || !__YUANHUB_SITE__ ? null : Object.freeze(__YUANHUB_SITE__)

export function siteTitle(title) {
  if (!site || !title) return title
  return title.includes(site.name) ? title : title + ' ｜ ' + site.name
}
