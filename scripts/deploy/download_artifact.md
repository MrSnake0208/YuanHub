# 服务器主动拉取构建产物测速

[`download_artifact.py`](download_artifact.py) 是独立的公开产物下载工具。仅访问 YuanHub 的 GitHub Actions 产物，不解压、不运行、不激活。前端和 Rust 后端 prepare 默认[由服务器主动拉取](../../docs/monorepo-operations.md#发布传输方式)，通过[前端](../../frontend/docs/deployment.md#前端固定-ssh-入口)或[后端固定入口](../../backend-rs/deploy/upgrade.md)调用预装的下载器。更新该文件须同步重装服务器工具。下载失败不会自动改为 SSH 推送。

## 输入与信任边界

在可信的本机或 Actions 任务里从 GitHub 官方读取本次运行的元数据。先将 `RUN_ID` 设为对应工作流的数字编号，核对提交、版本、运行批次和产物名称，再取同一份 ZIP 的 ID、大小及 SHA-256，分别设为 `ARTIFACT_ID`、`SIZE` 和 `DIGEST`。摘要属于 Actions 外层 ZIP，不能用内部归档或清单的摘要代替。

```bash
gh api "repos/MrSnake0208/YuanHub/actions/runs/$RUN_ID/artifacts" \
  --jq '.artifacts[] | select(.expired == false) | [.name, .id, .size_in_bytes, .digest] | @tsv'
```

只向服务器传递公开产物的标识、大小和可信摘要。镜像会看到仓库名、运行编号和产物编号，禁止用于私密文件。工具不读取 GitHub Token，也不向镜像转发临时签名链接。校验失败时停止，不能把镜像响应当作可信摘要。

## 测速与保存

需要 Python 3.10+，只用标准库。以下命令在待测机器上执行，四个变量对应上一步选定的同一条产物记录。

```bash
python3 scripts/deploy/download_artifact.py --run-id "$RUN_ID" \
  --artifact-id "$ARTIFACT_ID" --size "$SIZE" --sha256 "$DIGEST" --benchmark
```

用 `--mirror gh-proxy.org` 或 `--mirror gh-proxy.com` 固定入口，依次传 `--workers 1` 和 `--workers 4`，避免不同测速任务互抢带宽。单路在探测后用一个请求取余下内容。默认 4 路，每段最多 4 MiB，可用 `--part-mib` 调整。并发上限为每进程 6 路。

独立测速省略 `--mirror` 和 `--ordered-mirrors` 时并行探测两条线路，复用最快入口返回的前 256 KiB。分段时另一路也承担一个有效分段，后续按传输速率选线。失败分段最多重试两次，优先切换入口。连接超时为 5 秒，读超时为 10 秒，`--timeout` 默认给整次请求 150 秒预算。镜像均忽略 Range 时，改用单流完整下载。工具拒绝重定向，不对其他域名发起请求，也不会执行解压。

发布接收脚本使用 `--ordered-mirrors`，并行探测两个镜像，优先从支持分段的 `gh-proxy.org` 取数据，失败后切换到 `gh-proxy.com`。正式激活阶段不会重新下载。

`--benchmark` 使用临时文件，完成后不留产物。需要保留文件时改用 `--output <新文件路径>`，父目录必须存在。只在长度和完整 SHA-256 验证通过后发布文件，拒绝覆盖已有路径。

成功时最后一行 JSON 包含探测耗时 `probe_s`、后续下载耗时 `transfer_s`、含校验的总耗时 `total_s`、重试次数 `retries`、各入口贡献的有效字节数 `sources`。按总耗时比较，不把未传完的样本算作成功。网络失败、摘要不匹配或写入失败时返回非零退出码。
