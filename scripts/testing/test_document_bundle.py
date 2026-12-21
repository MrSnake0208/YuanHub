"""Only synthetic inputs under the ignored artifact root, no live deployment."""
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "backend/deploy/document-bundle.py"
START = "2020-01-01T00:00:00Z"
LATER = "2021-01-01T00:00:00Z"
FUTURE = "2099-01-01T00:00:00Z"


class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.hrefs = []
        self.tags = []

    def handle_starttag(self, tag, attrs):
        self.tags.append(tag)
        if tag == "a":
            self.hrefs.append(dict(attrs)["href"])


class DocumentBundleTest(unittest.TestCase):
    def setUp(self):
        artifacts = ROOT / ".test-artifacts"
        artifacts.mkdir(exist_ok=True)
        temp = tempfile.TemporaryDirectory(dir=artifacts)
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = {
            "site": "test", "approved": True, "contact": "help@example.com", "required_at": START,
            "documents": [self.doc("S"), self.doc("P")],
        }

    def doc(self, kind, version="one", change="initial", effective=START, text=None):
        data = (text or f"合成材料 {kind}\r\n<script>alert(1)</script>\n").encode()
        name = f"{kind}-{version}.txt"
        (self.root / name).write_bytes(data)
        entry = {
            "kind": kind, "id": version, "file": name, "sha256": hashlib.sha256(data).hexdigest(),
            "generation": 1, "change": change, "published_at": START, "effective_at": effective,
            "summary": "合成说明 <img src='https://example.com'>",
        }
        if kind == "P":
            entry["purposes"] = {"tools": 1, "sharing": 1, "feedbackDevice": 1}
        return entry

    def run_build(self, name="output", previous=None, *, fails=False, raw=None):
        source = self.root / "input.json"
        source.write_text(raw if raw is not None else json.dumps(self.source), encoding="utf-8")
        output = self.root / name
        mode = ["--initial"] if previous is None else ["--previous", str(previous)]
        result = subprocess.run([sys.executable, "-I", "-B", str(TOOL), str(source), "--output", str(output), *mode],
                                capture_output=True, text=True, cwd=self.root, check=False)
        if fails:
            self.assertNotEqual(result.returncode, 0)
            self.assertNotIn("Traceback", result.stderr)
            self.assertNotIn("YUANHUB_DOCUMENTS_SHA256", result.stdout)
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        package, = output.glob("*.json")
        checksum = hashlib.sha256(package.read_bytes()).hexdigest()
        self.assertEqual(package.name, f"{checksum}.json")
        self.assertEqual(result.stdout.strip(), f"YUANHUB_DOCUMENTS_SHA256={checksum}")
        self.assertEqual(package.stat().st_mode & 0o222, 0)
        return package

    def test_group_contact_is_text_only_and_strict(self):
        self.source["contact"] = "qq-group:123456789"
        page = (self.run_build().parent / "archive" / "contact.html").read_text(encoding="utf-8")
        self.assertIn("123456789", page)
        self.assertNotIn("mailto:", page)
        for value in ("123456789", "qq-group:00000", "qq-group:1234", "qq-group:123456789012", "qq-group:12345<"):
            self.source["contact"] = value
            self.run_build("bad", fails=True)

    def test_approved_pair_and_safe_independent_archive(self):
        package = self.run_build()
        self.assertEqual(package.read_bytes(), self.run_build("again").read_bytes())
        data = json.loads(package.read_bytes())
        self.assertEqual({doc["kind"] for doc in data["documents"]}, {"S", "P"})
        for doc in data["documents"]:
            self.assertIn("\r\n", doc["text"])
            self.assertEqual(hashlib.sha256(doc["text"].encode()).hexdigest(), doc["sha256"])
            self.assertNotIn("file", doc)
        archive = package.parent / "archive"
        self.assertIn("mailto:help@example.com", (archive / "contact.html").read_text(encoding="utf-8"))
        for kind in ("S", "P"):
            self.assertTrue((archive / "documents" / kind / "index.html").is_file())
        pages = list(archive.rglob("*.html"))
        self.assertEqual(len(pages), 6)
        for page in pages:
            parser = Links()
            content = page.read_text(encoding="utf-8")
            parser.feed(content)
            self.assertIn("暂时无法确认当前版本", content)
            self.assertFalse(set(parser.tags) & {"script", "link", "form", "img", "iframe", "base"})
            for href in parser.hrefs:
                if href != "mailto:help@example.com":
                    self.assertTrue((page.parent / href).resolve().is_relative_to(archive))
                    self.assertTrue((page.parent / href).is_file())
        self.run_build(fails=True)
        self.assertEqual(package.read_bytes(), self.run_build("third").read_bytes())

    def test_rejects_unapproved_draft_and_invalid_documents(self):
        original = json.dumps(self.source)
        for bad in (False, 1, "true"):
            self.source["approved"] = bad
            self.run_build(fails=True)
        for patch in [
            {"id": "draft"}, {"generation": True}, {"generation": 2**53}, {"summary": "【待确认】"},
            {"sha256": "0" * 64}, {"file": "../outside"}, {"published_at": FUTURE}, {"effective_at": FUTURE},
        ]:
            self.source = json.loads(original)
            self.source["documents"][0].update(patch)
            self.run_build(fails=True)
        self.source = json.loads(original)
        self.source["documents"][1]["purposes"].pop("tools")
        self.run_build(fails=True)
        self.source["documents"] = [self.doc("S", text="审阅稿"), self.doc("P")]
        self.run_build(fails=True)
        self.run_build(raw=original.replace('"approved": true', '"approved": true, "approved": true'), fails=True)
        self.assertFalse((self.root / "output").exists())

    def test_previous_inherits_history_and_rejects_overwrite_or_cross_site(self):
        old = self.run_build()
        old_data = old.read_bytes()
        self.source["documents"] = [self.doc("S", "two", "correction", LATER, "更正用合成正文")]
        new = self.run_build("new", old)
        self.assertEqual(old.read_bytes(), old_data)
        self.assertEqual(json.loads(new.read_bytes())["documents"][:2], json.loads(old_data)["documents"])
        self.source["documents"][0]["id"] = "one"
        self.run_build("bad", old, fails=True)
        self.source["documents"] = []
        self.source["site"] = "different"
        self.run_build("bad", old, fails=True)
        self.source["site"] = "test"
        bogus = self.root / ("0" * 64 + ".json")
        bogus.write_bytes(old_data)
        self.run_build("bad", bogus, fails=True)

    def test_purpose_and_generation_are_monotonic_and_correction_cannot_advance_them(self):
        old = self.run_build()
        change = self.doc("P", "two", "correction", LATER)
        change["purposes"]["tools"] = 2
        self.source["documents"] = [change]
        self.run_build("bad", old, fails=True)
        change["change"] = "substantive"
        new = self.run_build("new", old)
        self.source["documents"] = [self.doc("P", "three", "correction", FUTURE)]
        self.run_build("bad", new, fails=True)
        terms = self.doc("S", "two", "substantive", LATER)
        self.source["documents"] = [terms]
        terms.update(generation=2, published_at=LATER)
        self.run_build("bad", old, fails=True)
        terms["published_at"] = START
        newer = self.run_build("newer", old)
        self.source["documents"] = [self.doc("S", "three", "substantive", FUTURE)]
        self.run_build("bad", newer, fails=True)

    def test_withdrawal_keeps_announced_plan_and_requires_another_id(self):
        old = self.run_build()
        self.source["documents"] = [dict(self.doc("S", "plan", "substantive", FUTURE), generation=2)]
        planned = self.run_build("planned", old)
        self.source["withdrawals"] = [{"kind": "S", "id": "plan", "withdrawn_at": LATER}]
        self.run_build("bad", planned, fails=True)
        self.source["documents"][0]["id"] = "replacement"
        replacement = self.run_build("new", planned)
        docs = json.loads(replacement.read_bytes())["documents"]
        self.assertEqual(next(d for d in docs if d["id"] == "plan")["withdrawn_at"], LATER)
        self.source["withdrawals"][0]["id"] = "one"
        self.run_build("bad", planned, fails=True)


if __name__ == "__main__":
    unittest.main()
