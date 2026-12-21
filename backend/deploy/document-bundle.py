"""Build an approved document catalogue and a standalone, read-only archive."""
import argparse
from datetime import datetime, timezone
from hashlib import sha256
from html import escape
import json
from pathlib import Path
import re

LIMIT = 4_194_304
KEY = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,63}")
DRAFT = re.compile(r"【待|尚未生效|审阅稿|待填|待确认|待补充|待定稿|草稿|占位符|\{\{|\b(?:TODO|TBD|FIXME|DRAFT)\b", re.I)
TITLES = {"S": "用户服务协议", "P": "隐私政策"}
PURPOSES = {"sharing", "tools", "feedbackDevice"}
ROOT = {"approved", "site", "contact", "required_at", "documents"}
META = {"kind", "id", "generation", "published_at", "effective_at", "summary", "sha256"}


def require(valid, message):
    if not valid:
        raise ValueError(message)


def read(path, limit=LIMIT):
    require(not path.is_symlink() and path.is_file(), "需要本地普通文件")
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    require(0 < len(data) <= limit, "文件为空或超出限制")
    return data


def unique(pairs):
    result = {}
    for name, value in pairs:
        require(name not in result, "JSON 字段重复")
        result[name] = value
    return result


def parse(data):
    return json.loads(data.decode("utf-8"), object_pairs_hook=unique)


def string(value, limit):
    require(isinstance(value, str) and value.strip() and "\0" not in value, "缺少文本或含空字符")
    require(len(value.encode("utf-16-le")) <= 2 * limit and not DRAFT.search(value), "文本超长或仍含草稿标记")
    return value


def instant(value):
    require(isinstance(value, str) and re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?Z", value),
            "时间须为 UTC ISO 8601，精确到秒或微秒，以 Z 结尾")
    return datetime.fromisoformat(value[:-1] + "+00:00")


def revision(number):
    require(type(number) is int and 1 <= number <= 9_007_199_254_740_991, "版本代次越界")


def validate_root(root, source=False):
    require(type(root) is dict and ROOT <= root.keys() <= ROOT | ({"withdrawals"} if source else set()),
            "清单字段不完整或含未知字段")
    require(root["approved"] is True, "需要明确 approved=true")
    require(KEY.fullmatch(string(root["site"], 64)), "站点标识无效")
    require(re.fullmatch(r"(?:qq-group:[1-9][0-9]{4,10}|[a-zA-Z0-9._+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,})", string(root["contact"], 254)), "联系邮箱或 QQ 群号无效")
    instant(root["required_at"])
    require(type(root["documents"]) is list and len(root["documents"]) <= 256, "文档清单格式或数量无效")


def validate_document(doc, now):
    require(type(doc) is dict and doc.get("kind") in ("S", "P"), "文种必须为 S 或 P")
    keys = META | {"text"} | ({"purposes"} if doc["kind"] == "P" else set())
    require(keys <= doc.keys() <= keys | {"withdrawn_at"}, "文档字段不完整或含未知字段")
    require(KEY.fullmatch(string(doc["id"], 64)), "版本标识无效")
    string(doc["summary"], 600)
    text = string(doc["text"], 120_000)
    require(sha256(text.encode()).hexdigest() == doc["sha256"], "正文与审核摘要不符")
    revision(doc["generation"])
    if doc["kind"] == "P":
        purposes = doc["purposes"]
        require(type(purposes) is dict and purposes.keys() == PURPOSES, "隐私政策的用途版本不完整")
        for value in purposes.values():
            revision(value)
    published = instant(doc["published_at"])
    effective = instant(doc["effective_at"])
    require(published <= now and published <= effective, "未发布版本或时间顺序错误")
    if "withdrawn_at" in doc:
        withdrawn = instant(doc["withdrawn_at"])
        require(published <= withdrawn < effective and withdrawn <= now, "撤回时间无效")


def validate_series(root, now, changes):
    seen = set()
    for doc in root["documents"]:
        validate_document(doc, now)
        key = (doc["kind"], doc["id"].lower())
        require(key not in seen, "版本标识重复或存在文件名冲突")
        seen.add(key)
    for kind in TITLES:
        active = sorted((d for d in root["documents"] if d["kind"] == kind and "withdrawn_at" not in d),
                        key=lambda d: instant(d["effective_at"]))
        require(active and instant(active[0]["effective_at"]) <= min(instant(root["required_at"]), now),
                "两种文档都需要可用的生效版")
        previous = None
        for doc in active:
            change = "initial"
            if previous:
                require(instant(doc["effective_at"]) > instant(previous["effective_at"]), "同文种生效时间重复")
                require(doc["generation"] >= previous["generation"], "代次不得降级")
                prior_scope = previous.get("purposes", {})
                require(all(doc["purposes"][k] >= v for k, v in prior_scope.items()), "用途版本不得降级")
                advanced = doc["generation"] > previous["generation"]
                if kind == "S" and advanced:
                    require(instant(doc["published_at"]) < instant(doc["effective_at"]), "重大协议变更必须提前预告")
                if kind == "P" and advanced:
                    require(doc["purposes"] != prior_scope, "隐私政策实质变化须提高受影响的用途版本")
                change = "substantive" if advanced or doc.get("purposes", {}) != prior_scope else "correction"
            key = (kind, doc["id"])
            if key in changes:
                require(changes[key] == change, "变更分类与代次或用途版本不符")
            previous = doc


def assemble(manifest, previous, now):
    source = parse(read(manifest))
    validate_root(source, source=True)
    result = {key: source[key] for key in ROOT}
    result["documents"] = []
    if previous:
        data = read(previous)
        require(previous.name == sha256(data).hexdigest() + ".json", "历史包文件名与摘要不符")
        prior = parse(data)
        validate_root(prior)
        validate_series(prior, now, {})
        require(prior["site"] == source["site"] and prior["required_at"] == source["required_at"], "站点或强制生效时间发生变化")
        result["documents"].extend(prior["documents"])
    withdrawals = source.get("withdrawals", [])
    require(type(withdrawals) is list, "撤回清单格式错误")
    for withdrawal in withdrawals:
        require(type(withdrawal) is dict and withdrawal.keys() == {"kind", "id", "withdrawn_at"}, "撤回字段无效")
        target = next((d for d in result["documents"] if (d["kind"], d["id"]) == (withdrawal["kind"], withdrawal["id"])), None)
        require(target and "withdrawn_at" not in target and instant(target["effective_at"]) > now, "只能撤回历史包中尚未生效的计划")
        target["withdrawn_at"] = withdrawal["withdrawn_at"]
        validate_document(target, now)
    history = list(result["documents"])
    changes = {}
    for entry in source["documents"]:
        require(type(entry) is dict and {"file", "change"} <= entry.keys() <= META | {"purposes", "file", "change"},
                "审核清单须包含本地文件与变更分类")
        name = string(entry["file"], 255)
        require(Path(name).name == name and "/" not in name and "\\" not in name and name not in (".", ".."), "只允许清单同目录文件")
        doc = {k: v for k, v in entry.items() if k not in ("file", "change")}
        doc["text"] = read(manifest.parent / name, 480_000).decode("utf-8")
        validate_document(doc, now)
        for old in history:
            if old["kind"] == doc["kind"] and "withdrawn_at" not in old:
                require(instant(doc["effective_at"]) > instant(old["effective_at"]), "不能插入历史或覆盖预告，请先撤回未生效的原计划")
        changes[(doc["kind"], doc["id"])] = entry["change"]
        result["documents"].append(doc)
    validate_root(result)
    validate_series(result, now, changes)
    result["documents"].sort(key=lambda d: (instant(d["effective_at"]), d["kind"], d["id"]))
    data = json.dumps(result, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    require(len(data) <= LIMIT, "发布包超过 4 MiB")
    return result, data


def page(title, body):
    return f"""<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="no-referrer">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>{escape(title)}</title>
<style>body{{max-width:44rem;margin:auto;padding:1.25rem;color:#493b2c;background:#fffdf6;
font:1rem/1.8 system-ui,sans-serif;overflow-wrap:anywhere}}h1,h2{{line-height:1.4}}
a{{color:#79431f;text-underline-offset:.2em}}article{{white-space:pre-wrap}}li{{margin:.5rem 0}}</style></head>
<body><main><h1>{escape(title)}</h1><p>暂时无法确认当前版本。以下为只读归档，不能在此提交选择。</p>{body}</main></body></html>"""


def archive(root, directory):
    site = root["site"]
    contact = escape(root["contact"])
    if contact.startswith("qq-group:"):
        address = f'<p>联系站务或提出申请　QQ 群 {contact.removeprefix("qq-group:")}，入群后请私聊管理员。请勿在群里公开账号资料。</p>'
    else:
        address = f'<p>联系站务或提出申请　<a href="mailto:{contact}">{contact}</a></p>'
    back = '<a href="index.html">全部归档</a>'
    yield directory / "contact.html", page("联系站务", f"<p>适用站点　{site}</p>{address}{back}")
    links = {kind: [] for kind in TITLES}
    for doc in reversed(root["documents"]):
        kind, version, checksum = doc["kind"], doc["id"], doc["sha256"]
        title = f"{TITLES[kind]} · {version}"
        path = Path("versions", site, kind, version, checksum, "index.html")
        status = f"已撤回　{doc['withdrawn_at']}" if "withdrawn_at" in doc else f"生效时间　{doc['effective_at']}"
        links[kind].append(f'<li><a href="{path.as_posix()}">{title}</a>　{status}</li>')
        body = f"""<nav><a href="../../../../../index.html">全部归档</a>　<a href="../../../../../contact.html">联系站务</a></nav>
<p>适用站点　{site}<br>发布于　{doc['published_at']}<br>{status}</p>
<p>变更说明　{escape(doc['summary'])}</p><p>正文 SHA-256　<code>{checksum}</code></p>
<article>{escape(doc['text'])}</article>"""
        yield directory / path, page(title, body)
    nav = '<a href="contact.html">联系站务或提出申请</a>'
    for kind, title in TITLES.items():
        items = "".join(links[kind]).replace('href="versions/', 'href="../../versions/')
        yield directory / "documents" / kind / "index.html", page(
            f"{site} · {title}", '<a href="../../contact.html">联系站务或提出申请</a><ul>' + items + "</ul>")
        nav += f'<h2><a href="documents/{kind}/index.html">{title}</a></h2><ul>{"".join(links[kind])}</ul>'
    yield directory / "index.html", page(f"{site} · 文档归档", nav)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--initial", action="store_true")
    mode.add_argument("--previous", type=Path)
    args = parser.parse_args()
    try:
        root, data = assemble(args.manifest, args.previous, datetime.now(timezone.utc))
        digest = sha256(data).hexdigest()
        args.output.mkdir()
        for path, text in archive(root, args.output / "archive"):
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as stream:
                stream.write(text.encode())
        package = args.output / (digest + ".json")
        with package.open("xb") as stream:
            stream.write(data)
        package.chmod(0o444)
        print("YUANHUB_DOCUMENTS_SHA256=" + digest)
    except FileExistsError:
        parser.exit(1, "必须使用全新的输出目录，不能覆盖已有文件。\n")
    except (OSError, UnicodeError, TypeError, json.JSONDecodeError, RecursionError):
        parser.exit(1, "文档读写或编码错误，请检查本地文件及清单格式。\n")
    except ValueError as error:
        parser.exit(1, f"未生成发布包。{error}\n")


if __name__ == "__main__":
    main()
