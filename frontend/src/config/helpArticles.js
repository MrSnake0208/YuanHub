// 帮助中心发布文章后填入 id；未配置的入口不显示。
const HELP_ARTICLE_IDS = {
  inventory: '',
  operator: '',
  recruitment: ''
}

export function helpArticleRoute(page) {
  const id = HELP_ARTICLE_IDS[page]
  return id ? { name: 'help-article', params: { id } } : null
}
