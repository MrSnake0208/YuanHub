# 嵌入模块 OCR 资源

嵌入模块的文件清单见 [manifest](../../../docs/yuanstar-embed-manifest.json)。更新时使用[同步脚本](../../../scripts/sync-yuanstar-embed.mjs)，避免手工替换单个文件。模型与字典包括以下文件。

- `PP-OCRv6_det_small.onnx`
- `ch_ppocr_mobile_v2.0_cls_mobile.onnx`
- `PP-OCRv6_rec_small.onnx`
- `ppocrv6_chars.txt`

资源分发、压缩及缓存配置见 [OCR 传输说明](../../../docs/ocr-transport-compression.md)。
