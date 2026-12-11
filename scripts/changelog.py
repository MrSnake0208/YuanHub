"""Read, export and archive the player-facing release notes in CHANGELOG.md.

Used before a frontend release (``log``), by the release card / GitHub Release
renderer (``json`` / ``extract``) and by ``scripts.release`` during prepare
(``archive``). Kept dependency free on purpose: the same rules run on a laptop
and on a CI runner.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass, field
from datetime import date, datetime, timedelta, timezone
import json
from pathlib import Path
import re
import subprocess
import sys

from scripts.release_gate import version as release_version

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
BOUNDARY = re.compile(r'^ {0,3}#{1,2}(?=[ \t]|\r?$)[^\r\n]*', re.MULTILINE)
HEADING = re.compile(r'^###\s+(?P<title>.+?)\s*$')
MODULE = re.compile(r'^(?:\((?P<ascii>[^()]+)\)|（(?P<full>[^（）]+)）)\s*')
MENTIONS = re.compile(r'(?<!\S)@[\w-]+(?:\s+@[\w-]+)*$')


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


def parse_item(line: str) -> Item | None:
    if not line.startswith('- '):
        return None
    body = line[2:].strip()
    module = ''
    if body.startswith(('(', '（')):
        match = MODULE.match(body)
        if not match:
            return None
        module = (match.group('ascii') or match.group('full')).strip()
        if not module:
            return None
        body = body[match.end():]
    mentions = MENTIONS.search(body)
    users = mentions.group().split() if mentions else []
    if mentions:
        body = body[:mentions.start()].rstrip()
    if not body or re.search(r'(?<!\S)@[\w-]+', body):
        return None
    return Item(module, body, [user[1:] for user in users])


def parse_blocks(text: str) -> list[tuple[Block, int, int]]:
    """Keep source spans for archive; validate only the editable Unreleased block."""
    headings = list(BOUNDARY.finditer(text))
    blocks = []
    for index, heading in enumerate(headings):
        match = BLOCK.fullmatch(heading.group().strip())
        if not match:
            continue
        start = heading.start()
        end = headings[index + 1].start() if index + 1 < len(headings) else len(text)
        label = match.group('version').strip()
        pending = label.casefold() == UNRELEASED.casefold()
        line_number = text.count('\n', 0, start) + 1
        if pending and (blocks or match.group('date')):
            raise ValueError(f'CHANGELOG.md 第 {line_number} 行：[{UNRELEASED}] 必须是首个版本区块，且不能带日期')
        block = Block(UNRELEASED if pending else label, match.group('date'))
        key = None
        for number, raw in enumerate(text[start:end].splitlines()[1:], line_number + 1):
            line = raw.strip()
            if not line:
                continue
            heading_match = HEADING.fullmatch(line)
            if line.startswith('#'):
                key = section_key(heading_match.group('title')) if heading_match else None
                if pending and key is not None:
                    title = heading_match.group('title').casefold()
                    if title not in (LABELS[key].casefold(), LABELS[key].split(' ', 1)[1].casefold()):
                        key = None
                if key is not None or not pending:
                    continue
            item = parse_item(raw.rstrip()) if pending else parse_item(line)
            if key is not None and item is not None:
                block.sections[key].append(item)
            elif pending:
                raise ValueError(f'CHANGELOG.md 第 {number} 行：无法识别的待发布分类或条目：{line}')
        blocks.append((block, start, end))
    return blocks


def parse(text: str) -> tuple[str, list[Block]]:
    spans = parse_blocks(text)
    return normalize_header(text[:spans[0][1]] if spans else text), [block for block, _, _ in spans]


def normalize_header(header: str) -> str:
    """Keep the explanatory preamble; fall back to a minimal one for an empty file."""
    text = header.strip()
    return text if text else TEMPLATE_HEADER


def read(path: Path = CHANGELOG) -> tuple[str, list[Block]]:
    return parse(path.read_text(encoding='utf-8'))


def find(blocks: list[Block], version: str) -> Block | None:
    target = version.removeprefix(VERSION_TAG_PREFIX).removeprefix('v')
    for block in blocks:
        if block.version.casefold() == target.casefold():
            return block
    return None


def plan_archive(version: str, day: str | None = None, *, path: Path) -> tuple[Block, str | None]:
    """Return the version block and the new file contents, or None if already archived."""
    version = release_version(version)
    if day is not None:
        try:
            if date.fromisoformat(day).isoformat() != day:
                raise ValueError
        except ValueError:
            raise ValueError('--date 必须是合法日期（YYYY-MM-DD）') from None
    target_date = day or datetime.now(BEIJING).date().isoformat()
    text = path.read_bytes().decode('utf-8')
    spans = parse_blocks(text)
    blocks = [block for block, _, _ in spans]
    pending = find(blocks, UNRELEASED)
    existing = find(blocks, version)
    if pending is None or not pending.total():
        if existing is not None and existing.total():
            return existing, None
        raise ValueError(f'CHANGELOG.md 的 [{UNRELEASED}] 和 [{version}] 都没有条目；'
                         '先整理本次更新日志，或加 --no-changelog 跳过归档与公告')

    _, start, end = spans[0]
    newline = '\r\n' if '\r\n' in text[start:end] else '\n'
    template = '\n\n'.join([f'## [{UNRELEASED}]', *(f'### {label}' for label in LABELS.values())])
    template = template.replace('\n', newline) + newline * (2 if end < len(text) or existing is None else 1)
    additions = pending.to_markdown().replace('\n', newline)
    if existing is None:
        released = Block(version, target_date, pending.sections)
        archived = f'## [{version}] - {target_date}{newline * 2}{additions}{newline}'
        return released, text[:start] + template + archived + (newline if end < len(text) else '') + text[end:]

    target_index = blocks.index(existing)
    _, target_start, target_end = spans[target_index]
    target_block = text[target_start:target_end]
    if existing.date is None:
        heading = BOUNDARY.match(target_block)
        heading_end = heading.end()
        target_block = target_block[:heading_end] + f' - {target_date}' + target_block[heading_end:]
        existing.date = target_date
    # Append the new category sections without reserializing any existing content.
    separator = newline if target_block.endswith(newline) else newline * 2
    suffix = newline * (2 if target_end < len(text) else 1)
    for key, items in pending.sections.items():
        existing.sections[key].extend(items)
    return existing, (text[:start] + template + text[end:target_start] +
                      target_block + separator + additions + suffix + text[target_end:])


def archive(version: str, day: str | None = None, path: Path = CHANGELOG) -> Block:
    block, archived = plan_archive(version, day, path=path)
    if archived is not None:
        path.write_bytes(archived.encode('utf-8'))
    return block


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
        try:
            block = archive(args.version, args.date, path=path)
        except ValueError as error:
            raise SystemExit(str(error)) from None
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
