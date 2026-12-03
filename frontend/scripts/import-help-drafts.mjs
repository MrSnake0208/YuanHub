const endpoint = process.env.YUANHUB_HELP_API_BASE
const token = process.env.YUANHUB_HELP_TOKEN
if (!endpoint || !token) {
  console.error('请设置 YUANHUB_HELP_API_BASE 和 YUANHUB_HELP_TOKEN。')
  process.exit(1)
}

const base = new URL(endpoint)
const loopback = ['localhost', '127.0.0.1', '[::1]'].includes(base.hostname)
if (base.username || base.password || (base.protocol !== 'https:' && !(loopback && base.protocol === 'http:'))) {
  console.error('API 地址须使用 HTTPS，本机回环地址可使用 HTTP。')
  process.exit(1)
}

const drafts = [
  {
    id: 'starstone-ocr',
    title: '星石识别教程：截图要求、分类与重叠处理',
    aliases: ['星石怎么识别', '星石截图怎么截', '星石重叠怎么处理'],
    page_keys: ['star'],
    markdown: `导入截图并核对识别结果后，可以管理当前背包、养成计划与经验星曜。未登录时可先在本机使用，登录后同步当前账号数据。

## 导入截图

手机和电脑网页端均可手动上传 JPG、PNG 等图片。请使用同一账号、同一次背包查看过程的完整原始截图。截图过程中不要升级、分解、获得或消耗星石。

不要裁切、拼接或涂改截图，保留分类、完整行、等级、品质、名称与上下界面。

## 检查分类

系统会自动推荐截图分类。分错时可以拖到正确的池里，触屏可长按缩略图再拖动。

## 确认分类

逐池点击「确认本池」，或选择「一键确认全部分类」。

## 重复行标记

两张截图出现同一整行星石时，选中前后截图并添加重叠关系。没有重复可直接跳过。

## 开始识别

完成分类及重叠检查后，点击「开始识别」。

## 查看识别进度

首次识别需要下载本机识别资源，请保持页面前台并使用稳定网络。识别完成后进入背包整理，核对结果。

## 检查识别结果

每张截图都会保留对应的识别结果。通常只需核对看起来有问题的内容。

- **查看整页**：对照完整截图，确认这条结果的位置和上下文。
- **查看全部候选**：检查是否漏识或误识。
- **保留**：将候选保留为有效结果，也可恢复误归到「忽略」的星石。已经保留的正常结果无需再操作。
- **忽略**：这条内容不需要进入背包时，可以忽略。
- **修改**：名称、等级或品质有误时可手动更正。确认后会立即写回当前背包。
`
  },
  {
    id: 'battle-images-guide',
    title: '配队与操作图使用说明',
    aliases: ['配队图怎么做', '怎么制作操作图', '攻略怎么保存'],
    page_keys: ['battle-images'],
    markdown: `## 填写配队与操作

五位密探固定成列。点击练度可直接填写，点击密探、命盘、星石或动作可以展开编辑。在密探弹窗的「命盘」中按词条标记携带、必须或禁用。练度方案可复用单人或整队的练度、命盘与星石，未知信息可留空。

## 保存及导出

登录并选择游戏账号后，攻略随该账号保存到云端，仅本人可见。未登录时只保存在当前浏览器，清除浏览器数据会丢失。

在「我的攻略」中切换或新建。清空当前攻略会保留署名，可立即撤销。修改攻略不会写回账号档案。导出的 PNG 无法用来恢复攻略，图片和攻略均不会自动上传。
`
  },
  {
    id: 'inventory-import',
    title: '库存导入说明',
    aliases: ['库存怎么导入', '怎么导入库存备份', '库存支持什么文件'],
    page_keys: ['inventory'],
    markdown: `在库存页打开「导入/导出」，切换到导入并选择备份文件。

## 支持的文件

- **本站库存备份**：在库存页「导入/导出」里导出的文件，可以包含物品库存、密探心纸数量或奖励流水。
- **其他工具导出的库存文件**：可使用支持本站库存备份交换的工具导出的文件。
- **全部数据备份**：也可以从本站的全部数据备份导入对应库存数据。

可以使用「示例导入」了解格式。手头没有文件时，可在库存页手动盘点，或在个人页用 MaaYuan 同步。
`
  }
]

for (const draft of drafts) {
  const response = await fetch(new URL('/v1/admin/help/articles', base), {
    method: 'POST',
    redirect: 'error',
    signal: AbortSignal.timeout(15_000),
    headers: { Authorization: 'Bearer ' + token, 'Content-Type': 'application/json' },
    body: JSON.stringify(draft)
  })
  const payload = await response.json().catch(() => null)
  if (response.status === 409 && payload?.error?.code === 'help_article_id_conflict') {
    console.log('已存在，跳过 ' + draft.id)
    continue
  }
  if (!response.ok || payload?.data?.id !== draft.id) {
    console.error('导入失败 ' + draft.id + '（HTTP ' + response.status + '）')
    process.exitCode = 1
    break
  }
  console.log('已建立草稿 ' + draft.id)
}
