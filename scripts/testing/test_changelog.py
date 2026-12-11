"""CHANGELOG.md 解析与归档的定向测试。"""
from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from scripts import changelog

SAMPLE = """# 更新日志

说明文字。

## [Unreleased]

### ✨ 新功能
- (心纸统计) 新增「离目标最近」排序。 @alice @bob
- 帮助中心搜索优先。

### 🚀 优化

### 🐛 Bug 修复
- （密探录入）修复补齐命盘时重复编号。 @alice

### 📚 文档
- 补充发布说明。

## [0.5.0] - 2026-11-01

### ✨ 新功能
- 旧版本功能。
"""


class ParseTest(unittest.TestCase):
    def test_parses_modules_users_and_optional_fields(self):
        _, blocks = changelog.parse(SAMPLE)
        unreleased = changelog.find(blocks, 'Unreleased')
        self.assertIsNotNone(unreleased)
        new = unreleased.sections['new']
        self.assertEqual(2, len(new))
        self.assertEqual('心纸统计', new[0].module)
        self.assertEqual(['alice', 'bob'], new[0].users)
        self.assertEqual('', new[1].module)
        self.assertEqual([], new[1].users)
        fix = unreleased.sections['fix']
        self.assertEqual('密探录入', fix[0].module)
        self.assertEqual(['alice'], fix[0].users)

    def test_markdown_drops_empty_categories(self):
        _, blocks = changelog.parse(SAMPLE)
        markdown = changelog.find(blocks, 'Unreleased').to_markdown()
        self.assertIn('### ✨ 新功能', markdown)
        self.assertIn('### 🐛 Bug 修复', markdown)
        self.assertNotIn('### 🚀 优化', markdown)
        self.assertIn('- (心纸统计) 新增「离目标最近」排序。 @alice @bob', markdown)

    def test_json_keeps_only_populated_sections(self):
        _, blocks = changelog.parse(SAMPLE)
        payload = changelog.find(blocks, 'Unreleased').to_json()
        self.assertEqual('Unreleased', payload['version'])
        self.assertIsNone(payload['date'])
        self.assertEqual(['new', 'fix', 'doc'], [section['key'] for section in payload['sections']])
        self.assertEqual('✨ 新功能', payload['sections'][0]['label'])
        self.assertEqual(dict(module='心纸统计', text='新增「离目标最近」排序。', users=['alice', 'bob']),
                         payload['sections'][0]['items'][0])

    def test_version_lookup_accepts_tag_prefix(self):
        _, blocks = changelog.parse(SAMPLE)
        self.assertIsNotNone(changelog.find(blocks, 'frontend/v0.5.0'))
        self.assertIsNone(changelog.find(blocks, '9.9.9'))


class ArchiveTest(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.path = Path(self.folder.name) / 'CHANGELOG.md'
        self.path.write_text(SAMPLE, encoding='utf-8')
        self.addCleanup(self.folder.cleanup)

    def test_archive_moves_items_and_reopens_unreleased(self):
        released = changelog.archive('0.6.0', '2026-12-11', path=self.path)
        self.assertEqual('2026-12-11', released.date)
        header, blocks = changelog.read(self.path)
        self.assertEqual([block.version for block in blocks], ['Unreleased', '0.6.0', '0.5.0'])
        self.assertEqual(0, blocks[0].total())
        self.assertEqual(4, blocks[1].total())
        self.assertIn('## [0.6.0] - 2026-12-11', self.path.read_text(encoding='utf-8'))
        self.assertIn('# 更新日志', header)

    def test_archive_merges_when_block_already_exists(self):
        changelog.archive('0.6.0', '2026-12-11', path=self.path)
        # 重新补一条待发布条目，模拟上次 prepare 失败后重试。
        text = self.path.read_text(encoding='utf-8')
        text = text.replace('## [0.6.0] - 2026-12-11\n', '## [0.6.0] - 2026-12-11\n\n<!-- 保留原文 -->\n')
        self.path.write_text(text.replace('### ✨ 新功能\n\n### 🚀 优化', '### ✨ 新功能\n- 补录条目。\n\n### 🚀 优化'),
                            encoding='utf-8')
        changelog.archive('0.6.0', '2026-12-12', path=self.path)
        _, blocks = changelog.read(self.path)
        versions = [block.version for block in blocks]
        self.assertEqual(1, versions.count('0.6.0'))
        merged = changelog.find(blocks, '0.6.0')
        self.assertEqual('2026-12-11', merged.date)
        self.assertEqual(5, merged.total())
        self.assertEqual('补录条目。', merged.sections['new'][-1].text)
        self.assertIn('<!-- 保留原文 -->', self.path.read_text(encoding='utf-8'))

    def test_archive_requires_entries(self):
        changelog.archive('0.6.0', '2026-12-11', path=self.path)
        with self.assertRaises(ValueError):
            changelog.archive('0.6.1', path=self.path)

    def test_existing_version_must_contain_entries_to_skip(self):
        self.path.write_text('## [Unreleased]\n\n## [0.6.0] - 2026-12-11\n\n### ✨ 新功能\n', encoding='utf-8')
        with self.assertRaisesRegex(ValueError, '都没有条目'):
            changelog.archive('0.6.0', path=self.path)
        with self.assertRaisesRegex(ValueError, '都没有条目'):
            changelog.plan_archive('0.6.0', path=self.path)

    def test_archive_does_not_write_again_when_already_archived(self):
        changelog.archive('0.6.0', '2026-12-11', path=self.path)
        once = self.path.read_bytes()
        self.assertEqual(4, changelog.archive('0.6.0', path=self.path).total())
        self.assertEqual(once, self.path.read_bytes())

    def test_archive_only_replaces_pending_block_and_preserves_surrounding_bytes(self):
        preamble = '# 更新日志\r\n\r\n说明文字。  \r\n\r\n'
        history = '## [0.5.0] - 2026-11-01\r\n\r\n<!-- 旧说明 -->\r\n\r\n### 其他\r\n* 旧格式'
        self.path.write_bytes((preamble + '## [uNrElEaSeD]\r\n\r\n### 新功能\r\n- 新条目\r\n\r\n' + history).encode())
        original = self.path.read_bytes()
        self.assertEqual(1, changelog.find(changelog.read(self.path)[1], 'UNRELEASED').total())
        preview, contents = changelog.plan_archive('0.6.0', '2026-12-11', path=self.path)
        self.assertEqual(original, self.path.read_bytes())
        self.assertEqual(preview, changelog.archive('0.6.0', '2026-12-11', path=self.path))
        archived = self.path.read_bytes()
        self.assertEqual(contents.encode(), archived)
        self.assertTrue(archived.startswith((preamble + '## [Unreleased]\r\n').encode()))
        self.assertTrue(archived.endswith(history.encode()))

    def test_invalid_pending_lines_are_reported_before_writing(self):
        for line in ('### 未知分类', '* 非约定的列表', '-\t非约定的列表', '- (模块名)', '- (括号没闭合',
                     '- @alice', '- 提到 @alice 后还有说明', '直接写说明'):
            with self.subTest(line=line):
                original = f'## [Unreleased]\n\n### ✨ 新功能\n- 一条有效条目\n{line}\n'.encode()
                self.path.write_bytes(original)
                with self.assertRaisesRegex(ValueError, '第 5 行'):
                    changelog.plan_archive('0.6.0', path=self.path)
                with self.assertRaisesRegex(ValueError, '第 5 行'):
                    changelog.archive('0.6.0', path=self.path)
                self.assertEqual(original, self.path.read_bytes())

    def test_unreleased_must_be_first_version_block_for_lookup_and_archive(self):
        self.path.write_text('## [0.5.0]\n\n' + SAMPLE[SAMPLE.index('## [Unreleased]'):], encoding='utf-8')
        with self.assertRaisesRegex(ValueError, '第 3 行'):
            changelog.find(changelog.read(self.path)[1], 'Unreleased')
        with self.assertRaisesRegex(ValueError, '第 3 行'):
            changelog.archive('0.6.0', path=self.path)

    def test_invalid_archive_date_leaves_file_untouched(self):
        original = self.path.read_bytes()
        for day in ('', '20261211', '2026-02-29', '0000-01-01'):
            with self.subTest(day=day), self.assertRaisesRegex(ValueError, '合法日期'):
                changelog.archive('0.6.0', day, path=self.path)
        self.assertEqual(original, self.path.read_bytes())


if __name__ == '__main__':
    unittest.main()
