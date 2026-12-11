"""Read, export and archive the player-facing release notes in CHANGELOG.md.

Used before a frontend release (``log``), by the release card / GitHub Release
renderer (``json`` / ``extract``) and by ``scripts.release`` during prepare
(``archive``). Kept dependency free on purpose: the same rules run on a laptop
and on a CI runner.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
CHANGELOG = ROOT / 'CHANGELOG.md'
UNRELEASED = 'Unreleased'
BEIJING = timezone(timedelta(hours=8))
VERSION_TAG_PREFIX = 'frontend/'

# Ordered; the first matching heading wins.
SECTIONS = (
    ('new', '✨ 新功能', re.compile(r'新功能')),
    ('opt', '🚀 优化', re.compile(r'优化')),
    ('fix', '🐛 Bug 修复', re.compile(r'Bug\s*修复', re.IGNORECASE)),
    ('doc', '📚 文档', re.compile(r'文档')),
)
LABELS = {key: label for key, label, _ in SECTIONS}
TEMPLATE_HEADER = '# 更新日志'

BLOCK = re.compile(r'^##\s+\[(?P<version>[^\]]+)\](?:\s*-\s*(?P<date>\d{4}-\d{2}-\d{2}))?\s*$')
HEADING = re.compile(r'^###\s+(?P<title>.+?)\s*$')
ITEM = re.compile(r'^-\s+(?:\((?P<module_a>[^)]*)\)|（(?P<module_b>[^）]*)）)?\s*'
                  r'(?P<text>.+?)\s*(?P<users>(?:@[\w-]+\s*)*)$')
USER = re.compile(r'@([\w-]+)')


@dataclass
class Item:
    module: str
    text: str
    users: list[str] = field(default_factory=list)

    def to_markdown(self) -> str:
        parts = ['-']
        if self.module:
            parts.append(f'({self.module})')
        parts.append(self.text)
        if self.users:
            parts.append(' '.join('@' + user for user in self.users))
        return ' '.join(parts)

    def to_json(self) -> dict:
        return dict(module=self.module, text=self.text, users=list(self.users))


@dataclass
class Block:
    version: str
    date: str | None = None
    sections: dict[str, list[Item]] = field(default_factory=lambda: {key: [] for key, _, _ in SECTIONS})

    def total(self) -> int:
        return sum(len(items) for items in self.sections.values())

    def to_json(self) -> dict:
        return dict(
            version=self.version,
            date=self.date,
            sections=[
                dict(key=key, label=LABELS[key], items=[item.to_json() for item in self.sections[key]])
                for key, _, _ in SECTIONS if self.sections[key]
            ],
        )

    def to_markdown(self) -> str:
        """Body of the block: category headings plus items; empty categories are dropped."""
        lines: list[str] = []
        for key, label, _ in SECTIONS:
            items = self.sections[key]
            if not items:
                continue
            if lines:
                lines.append('')
            lines.append(f'### {label}')
            lines.extend(item.to_markdown() for item in items)
        return '\n'.join(lines)


def section_key(title: str) -> str | None:
    for key, _, pattern in SECTIONS:
        if pattern.search(title):
            return key
    return None


def parse(text: str) -> tuple[str, list[Block]]:
    """Split a changelog into its preamble and its version blocks.

    Unknown headings and prose are ignored so a stray note never breaks a release.
    """
    header: list[str] = []
    blocks: list[Block] = []
    current: Block | None = None
    key: str | None = None
    for raw in text.splitlines():
        line = raw.strip()
        match = BLOCK.match(line)
        if match:
            current = Block(match.group('version').strip(), match.group('date'))
            blocks.append(current)
            key = None
            continue
        if current is None:
            header.append(raw)
            continue
        if line.startswith('#'):
            heading = HEADING.match(line)
            key = section_key(heading.group('title')) if heading else None
            continue
        if key is None or not line.startswith('-'):
            continue
        item = ITEM.match(line)
        if not item:
            continue
        module = (item.group('module_a') or item.group('module_b') or '').strip()
        body = item.group('text').strip()
        users = [name for name in USER.findall(item.group('users') or '')]
        if body:
            current.sections[key].append(Item(module, body, users))
    return normalize_header('\n'.join(header)), blocks


def normalize_header(header: str) -> str:
    """Keep the explanatory preamble; fall back to a minimal one for an empty file."""
    text = header.strip()
    return text if text else TEMPLATE_HEADER


def read(path: Path = CHANGELOG) -> tuple[str, list[Block]]:
    return parse(path.read_text(encoding='utf-8'))


def find(blocks: list[Block], version: str) -> Block | None:
    target = version.removeprefix(VERSION_TAG_PREFIX).removeprefix('v')
    if target.lower() == UNRELEASED.lower():
        target = UNRELEASED
    for block in blocks:
        if block.version.lower() == target.lower():
            return block
    return None


def render(header: str, blocks: list[Block]) -> str:
    out = [header, '']
    for block in blocks:
        title = f'## [{block.version}]'
        if block.date:
            title += f' - {block.date}'
        out.append(title)
        out.append('')
        for key, label, _ in SECTIONS:
            out.append(f'### {label}')
            out.extend(item.to_markdown() for item in block.sections[key])
            out.append('')
    return '\n'.join(out).rstrip('\n') + '\n'


def ensure_unreleased(blocks: list[Block]) -> list[Block]:
    """Guarantee a leading Unreleased block without touching existing content."""
    if blocks and blocks[0].version == UNRELEASED:
        return blocks
    return [Block(UNRELEASED), *blocks]


def archive(version: str, day: str | None = None, path: Path = CHANGELOG) -> Block:
    """Move the Unreleased items into ``## [version] - date`` and re-open Unreleased.

    Running the same archive twice (for example after a failed prepare) merges into the
    existing block instead of creating a second one.
    """
    header, blocks = read(path)
    blocks = ensure_unreleased(blocks)
    pending = blocks[0]
    if not pending.total():
        raise ValueError(f'[{UNRELEASED}] 没有条目，先整理本次更新日志')
    target_date = day or datetime.now(BEIJING).date().isoformat()
    existing = find(blocks[1:], version)
    if existing is None:
        released = Block(version, target_date, {key: list(pending.sections[key]) for key, _, _ in SECTIONS})
        blocks.insert(1, released)
    else:
        released = existing
        for key, _, _ in SECTIONS:
            released.sections[key].extend(pending.sections[key])
        released.date = released.date or target_date
    pending.sections = {key: [] for key, _, _ in SECTIONS}
    path.write_text(render(header, blocks), encoding='utf-8')
    return released


def last_frontend_tag() -> str | None:
    try:
        tag = subprocess.check_output(
            ['git', 'describe', '--tags', '--abbrev=0', '--match', f'{VERSION_TAG_PREFIX}v*'],
            cwd=ROOT, text=True, stderr=subprocess.DEVNULL).strip()
    except subprocess.CalledProcessError:
        return None
    return tag or None


def log(limit: str | None = None) -> str:
    tag = last_frontend_tag()
    rev = f'{tag}..HEAD' if tag else 'HEAD'
    args = ['git', 'log', rev, '--pretty=format:%h %s (%an)']
    if limit:
        args.append(f'-{limit}')
    output = subprocess.check_output(args, cwd=ROOT, text=True).strip()
    scope = f'{tag}..HEAD' if tag else 'HEAD（还没有 frontend/v* tag）'
    return f'# {scope}\n{output}' if output else f'# {scope}\n没有新提交'


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description='整理并归档 CHANGELOG.md 的更新日志')
    parser.add_argument('--path', help='CHANGELOG.md 路径，默认仓库根目录')
    sub = parser.add_subparsers(dest='command', required=True)
    sub.add_parser('log', help='列出最近一个 frontend/v* tag 到 HEAD 的提交').add_argument('--limit')
    for name, help_text in (('extract', '输出该区块的 Markdown'), ('json', '输出该区块的结构化数据')):
        command = sub.add_parser(name, help=help_text)
        command.add_argument('version')
    archive_parser = sub.add_parser('archive', help='归档 Unreleased 到指定版本')
    archive_parser.add_argument('version')
    archive_parser.add_argument('--date')
    args = parser.parse_args(argv)
    path = Path(args.path).resolve() if args.path else CHANGELOG

    if args.command == 'log':
        print(log(args.limit))
        return 0
    if args.command == 'archive':
        block = archive(args.version, args.date, path=path)
        print(f'归档 {block.version}：{block.total()} 条')
        return 0
    _, blocks = read(path)
    block = find(blocks, args.version)
    if block is None:
        raise SystemExit(f'CHANGELOG.md 里没有 [{args.version}] 区块')
    if args.command == 'extract':
        markdown = block.to_markdown()
        if not markdown:
            print(f'CHANGELOG.md 的 [{args.version}] 没有条目', file=sys.stderr)
            return 1
        print(markdown)
    else:
        print(json.dumps(block.to_json(), ensure_ascii=False, indent=2))
    return 0


if __name__ == '__main__':
    sys.exit(main())
