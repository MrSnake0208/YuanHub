# 分享图字体

招募、年度回顾、密探 BOX、星石、配队、操作和购物账单共用[分享图字体模块](../../utils/shareImageFonts.js)。仅离屏画布使用以下可变字体，许可均为 SIL Open Font License 1.1。

| 用途 | Fontsource 包 | 版本 | 字重 |
| --- | --- | --- | --- |
| 正文及数字中的中文 | `@fontsource-variable/noto-sans-sc` | 5.3.2 | 100–900 |
| 宋体 | `@fontsource-variable/noto-serif-sc` | 5.3.2 | 200–900 |
| 数字及拉丁字母 | `@fontsource-variable/archivo` | 5.3.1 | 100–900 |

导出时按需读取包内的 `index.css` 分片规则，按文字和字重请求 WOFF2。Fontsource 的字体文件不随前端构建分发，本地补字文件独立加载。主文档与克隆文档都等待字体加载后再测量。

首次依次尝试 `registry.npmmirror.com`、`fastly.jsdelivr.net`、`cdn.jsdmirror.com`。每次只启用一个源，加载出错、未匹配到字体或等待超过 12 秒时移除该源并换源。后续导出优先使用本次页面会话中成功的源。所有源均失败时停止出图，可检查网络后重试。

## 发布公告卡片

[发布公告模板](../../../../tools/release-card/template.html) 仍使用本地的 `SourceHanSansCN-VF.woff2`，许可见 [SourceHanSans-LICENSE.txt](SourceHanSans-LICENSE.txt)。

## 本地补字

两套字体均包含稺（U+7A3A，密探徐稺）、䵋（U+4D4B，密探士䵋）、鵩（U+9D69，成就鵩鸟承尘）。

### 黑体

分享图的 `--font-b` 和 `--font-d` 用 `YuanHub Sans Ext` 补字。文件 `SourceHanSansCN-VF-ext.woff2` 由本目录的 [Adobe Source Han Sans CN 2.005](https://github.com/adobe-fonts/source-han-sans/tree/release/Variable/WOFF2/TTF/Subset) 生成，沿用 [SIL OFL 1.1](SourceHanSans-LICENSE.txt)。原字体的最细字重为 250，子集将其映射到 100，采用 Noto Sans SC 的字重曲线，保留 300–900 的对应关系。

在 `frontend/` 安装项目依赖后，使用带有 FontTools 和 Brotli 的 Python 环境生成子集。

```sh
python - <<'PY'
from fontTools import subset
from fontTools.ttLib import TTFont

font = TTFont("src/assets/fonts/SourceHanSansCN-VF.woff2")
options = subset.Options()
options.name_IDs = ["*"]
options.layout_features = ["vert", "vrt2"]
sub = subset.Subsetter(options)
sub.populate(text="稺䵋鵩")
sub.subset(font)

axis = font["fvar"].axes[0]
axis.minValue = axis.defaultValue = font["OS/2"].usWeightClass = 100
font["fvar"].instances[0].coordinates["wght"] = 100
light = font["STAT"].table.AxisValueArray.AxisValue[0]
light.NominalValue = light.RangeMinValue = 100
font["avar"] = TTFont("node_modules/@fontsource-variable/noto-sans-sc/files/noto-sans-sc-4-wght-normal.woff2")["avar"]
for record in font["name"].names:
    name = record.toUnicode().replace("Source Han Sans CN VF", "YuanHub Sans Ext")
    record.string = name.replace("SourceHanSansCNVF", "YuanHubSansExt").encode(record.getEncoding())
font.flavor = "woff2"
font.save("src/assets/fonts/SourceHanSansCN-VF-ext.woff2")
PY
```

### 宋体

- 用途：补充 Google 版 Noto Serif SC 缺失的字符，经 `--font-s` 逐字回退。
- 来源：[notofonts/noto-cjk 的简体中文衬线字体](https://github.com/notofonts/noto-cjk/tree/main/Serif/OTF/SimplifiedChinese)，源字体版本均为 2.003。
- `NotoSerifCJKsc-SemiBold-ext.woff2`：字重 600，源文件 `NotoSerifCJKsc-SemiBold.otf`，SHA-256：`d627b53dbcde61e07de1498d2623a8b287f78585ffbc90cc0618d0caaa2ed6b0`。
- `NotoSerifCJKsc-Bold-ext.woff2`：字重 700，源文件 `NotoSerifCJKsc-Bold.otf`，SHA-256：`8af07d4b6c2e82bcc72a30e066eaf295f11b9424f4aad2eaa9fe0e9c3b38fc73`。
- `NotoSerifCJKsc-Black-ext.woff2`：字重 900，源文件 `NotoSerifCJKsc-Black.otf`，SHA-256：`2c2af226af6170ac28730be03b16ee7ffa6144fe54471d9ebe8a03de97b58160`。
- 许可：SIL OFL 1.1。
- 生成命令：将 `<字重>` 分别替换为 `SemiBold`、`Bold`、`Black`，各运行一次。

  ```sh
  pyftsubset NotoSerifCJKsc-<字重>.otf --text='稺䵋鵩' --flavor=woff2 --layout-features='vert,vrt2' --name-IDs='*' --output-file=NotoSerifCJKsc-<字重>-ext.woff2
  ```

### 新增补字

1. 核对 Noto Sans SC 和 Noto Serif SC 的分片范围及两套源字体的字形。
2. 同时更新黑体的 `sub.populate` 和宋体的 `--text`，重新生成一个黑体可变子集和三个宋体子集。
3. 同步更新分享图字体模块中的 `extraGlyphs` 和黑体 `unicode-range`、[全站样式](../../styles/main.css) 中三条宋体 `unicode-range`，以及本文的字符清单。
