"""Offline regression tests for the bundled single-chapter client integration."""

from __future__ import annotations

import json
import os
import stat
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parent.parent / "scripts"
sys.path.insert(0, str(SCRIPTS))

import export_errors  # noqa: E402
import export_fanqie_reader as exporter  # noqa: E402


class FakeResponse:
    def __init__(self, payload: dict | str, status_code: int = 200) -> None:
        self.status_code = status_code
        self._payload = payload
        self.text = payload if isinstance(payload, str) else json.dumps(payload, ensure_ascii=False)
        self.content = self.text.encode("utf-8")
        self.headers: dict[str, str] = {}

    def raise_for_status(self) -> None:
        if self.status_code >= 400:
            raise RuntimeError(f"HTTP {self.status_code}")

    def json(self) -> dict:
        if isinstance(self._payload, str):
            raise ValueError("not JSON")
        return self._payload

    def close(self) -> None:
        pass


def make_helper(directory: Path, payload: dict, exit_code: int = 0, args_log: Path | None = None) -> Path:
    helper = directory / "fake-chapter-client"
    helper.write_text(
        "\n".join(
            [
                f"#!{sys.executable}",
                "import json, sys",
                f"open({str(args_log or directory / 'args.json')!r}, 'w').write(json.dumps(sys.argv[1:]))",
                f"print({json.dumps(json.dumps(payload, ensure_ascii=False), ensure_ascii=False)})",
                f"raise SystemExit({exit_code})",
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    helper.chmod(helper.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return helper


def chapter_payload(entries: list[tuple[str, str]], *, ok: bool = True, error: str | None = None) -> dict:
    return {
        "ok": ok,
        "chapters": {
            item_id: {
                "chapterName": title,
                "rawContent": f"<p>{title}的完整测试正文。</p>" + ("本段用于检查章节长度与顺序。" * 4),
                "txtContent": "",
                "wordCount": 50,
                "isFree": True,
            }
            for item_id, title in entries
        },
        **({"error": error} if error else {}),
    }


class ClientTests(unittest.TestCase):
    def test_helper_missing_uses_legacy_path(self) -> None:
        with tempfile.TemporaryDirectory() as temp, mock.patch.dict(
            os.environ, {"FANQIE_CHAPTER_CLIENT": str(Path(temp) / "absent")}
        ):
            self.assertIsNone(exporter.fetch_batch_by_client("123456", ["1"], Path(temp)))

    def test_helper_success_and_state_argument(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            log = root / "args.json"
            helper = make_helper(root, chapter_payload([("101", "第一章")]), args_log=log)
            with mock.patch.dict(os.environ, {"FANQIE_CHAPTER_CLIENT": str(helper)}):
                got = exporter.fetch_batch_by_client("123456", ["101"], root / "cache")
            self.assertEqual(got["101"]["chapterName"], "第一章")
            args = json.loads(log.read_text(encoding="utf-8"))
            self.assertEqual(args[args.index("--state") + 1], str(root / "cache" / "device-v2.json"))
            self.assertEqual(args[args.index("--ids") + 1], "101")

    def test_partial_failure_keeps_downloaded_chapters_and_safe_message(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            helper = make_helper(
                root,
                chapter_payload(
                    [("101", "第一章")],
                    ok=False,
                    error="chapter device rejected (code 110); device replacement limit reached",
                ),
                exit_code=1,
            )
            with mock.patch.dict(os.environ, {"FANQIE_CHAPTER_CLIENT": str(helper)}), mock.patch(
                "sys.stderr"
            ):
                with self.assertRaises(exporter.BatchRequestError) as caught:
                    exporter.fetch_batch_by_client("123456", ["101", "102"], root / "cache")
            self.assertIn("101", caught.exception.chapters)
            self.assertNotIn("102", caught.exception.chapters)
            self.assertTrue(str(caught.exception).startswith("CHAPTER_DEVICE_LIMIT:"))
            message = export_errors.user_message(str(caught.exception))
            self.assertIn("已保留已下载章节", message)
            self.assertNotIn("replacement limit", message)

    def test_store_returned_chapters_is_ordered_and_atomic(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            cache = Path(temp)
            expected = {"102": "第二章", "101": "第一章"}
            returned = chapter_payload([("101", "第一章"), ("102", "第二章")])["chapters"]
            chapter_map: dict[str, dict] = {}
            exporter.store_returned_chapters(cache, expected, chapter_map, returned, ["102", "101"])
            saved = json.loads((cache / "102.json").read_text(encoding="utf-8"))
            self.assertEqual(saved["title"], "第二章")
            self.assertIn("第二章的完整测试正文", saved["content"])
            self.assertEqual(list(chapter_map), ["102", "101"])
            self.assertEqual(list(cache.glob("*.json.tmp")), [])


class OfflineExportTests(unittest.TestCase):
    def test_export_with_helper_and_resume_after_partial(self) -> None:
        good = [("7000000000000000001", "第一章"), ("7000000000000000002", "第二章")]
        page = 'window.__INITIAL_STATE__={"page":{"bookName":"离线样例","authorName":"本机","categoryV2":"[]"}};'
        directory = {
            "code": 0,
            "data": {
                "book_info": {"book_name": "离线样例", "author": "本机"},
                "item_data_list": [
                    {"item_id": item_id, "title": title} for item_id, title in good
                ],
            },
        }

        def fake_get(url: str, **kwargs: object) -> FakeResponse:
            if "/api/fqsearch/directory/" in url:
                return FakeResponse(directory)
            if url.startswith("https://fanqienovel.com/page/"):
                return FakeResponse(page)
            raise AssertionError(f"unexpected GET {url}")

        def fake_post(*args: object, **kwargs: object) -> FakeResponse:
            raise AssertionError("legacy chapter API must not be called while helper is active")

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            cache, output = root / "cache", root / "output"
            helper = make_helper(
                root,
                chapter_payload([good[0]], ok=False, error="chapter response has no content"),
                exit_code=1,
            )
            with mock.patch.dict(os.environ, {"FANQIE_CHAPTER_CLIENT": str(helper)}), mock.patch.object(
                exporter.requests, "get", side_effect=fake_get
            ), mock.patch.object(exporter.requests, "post", side_effect=fake_post), mock.patch(
                "sys.stderr"
            ):
                with self.assertRaises(exporter.BatchRequestError):
                    exporter.export_book(
                        "123456",
                        "",
                        1,
                        "http://offline.invalid",
                        output,
                        cache,
                        "fixture",
                        True,
                    )
            self.assertTrue((cache / "app" / "123456" / f"{good[0][0]}.json").is_file())
            self.assertFalse((cache / "app" / "123456" / f"{good[1][0]}.json").exists())
            self.assertFalse(output.exists())

            helper = make_helper(root, chapter_payload([good[1]]))
            with mock.patch.dict(os.environ, {"FANQIE_CHAPTER_CLIENT": str(helper)}), mock.patch.object(
                exporter.requests, "get", side_effect=fake_get
            ), mock.patch.object(exporter.requests, "post", side_effect=fake_post), mock.patch(
                "sys.stdout"
            ):
                report = exporter.export_book(
                    "123456",
                    "",
                    1,
                    "http://offline.invalid",
                    output,
                    cache,
                    "fixture",
                    True,
                )
            self.assertEqual(report["exported_count"], 2)
            self.assertEqual(report["unique_chapter_ids"], 2)
            self.assertTrue(Path(report["txt"]["path"]).is_file())
            with zipfile.ZipFile(report["epub"]["path"]) as archive:
                self.assertIsNone(archive.testzip())
                self.assertIn("第一章", archive.read("text/chapter-00001.xhtml").decode("utf-8"))
                self.assertIn("第二章", archive.read("text/chapter-00002.xhtml").decode("utf-8"))
            txt = Path(report["txt"]["path"]).read_text(encoding="utf-8")
            self.assertLess(txt.index("第一章的完整测试正文"), txt.index("第二章的完整测试正文"))
            self.assertTrue((Path(report["txt"]["path"]).parent / "verification.json").is_file())


if __name__ == "__main__":
    unittest.main()
