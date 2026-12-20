import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
import zipfile

import stage_bundled_runtime as sbr


class StageBundledRuntimeTests(unittest.TestCase):
    def test_plan_covers_all_three_release_platforms_with_valid_sha256(self):
        for platform in sbr.SUPPORTED_PLATFORMS:
            plan = sbr.build_plan(platform)
            self.assertEqual(plan["platform"], platform)
            self.assertEqual(plan["canonical_fonts_count"], 13)
            self.assertEqual(len(plan["tinytex_source"]["sha256"]), 64)
            for src in plan["pandoc_sources"]:
                self.assertEqual(len(src["sha256"]), 64)
                self.assertTrue(src["url"].startswith("https://github.com/jgm/pandoc/"))

    def test_extract_pandoc_binary_from_zip(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            zpath = root / "pandoc.zip"
            with zipfile.ZipFile(zpath, "w") as zf:
                zf.writestr("pandoc-3.15/bin/pandoc.exe", b"fake-pandoc-binary")

            out = root / "pandoc.exe"
            sbr.extract_pandoc_binary(zpath, "zip", "pandoc.exe", out)
            self.assertEqual(out.read_bytes(), b"fake-pandoc-binary")

    def test_extract_verified_fonts_rejects_corrupted_otf(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            zpath = root / "bad-fonts.zip"
            with zipfile.ZipFile(zpath, "w") as zf:
                zf.writestr("cm-unicode/cmunrm.otf", b"tampered-bytes")

            with self.assertRaisesRegex(ValueError, "SHA-256 inválido"):
                sbr.extract_verified_fonts_from_zips([zpath], root / "out")

    def test_extract_verified_fonts_succeeds_when_all_hashes_match(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            orig = dict(sbr.CANONICAL_FONT_SHA256)
            try:
                fake_bytes = b"OTTO-test-font"
                fake_hash = hashlib.sha256(fake_bytes).hexdigest()
                sbr.CANONICAL_FONT_SHA256.clear()
                sbr.CANONICAL_FONT_SHA256["cmunrm.otf"] = fake_hash

                zpath = root / "ok-fonts.zip"
                with zipfile.ZipFile(zpath, "w") as zf:
                    zf.writestr("nested/cmunrm.otf", fake_bytes)

                extracted = sbr.extract_verified_fonts_from_zips([zpath], root / "fonts")
                self.assertEqual(extracted, ["cmunrm.otf"])
                self.assertEqual((root / "fonts" / "cmunrm.otf").read_bytes(), fake_bytes)
            finally:
                sbr.CANONICAL_FONT_SHA256.clear()
                sbr.CANONICAL_FONT_SHA256.update(orig)

    def test_download_from_mirrors_falls_back_on_error(self):
        with TemporaryDirectory() as tmp:
            dest = Path(tmp) / "fonts.zip"
            calls = []
            orig = sbr.download_verified

            def fake_download(url, target, expected_sha256, *, allowed_hosts=None, timeout=120):
                calls.append(url)
                if len(calls) == 1:
                    raise OSError("SSL certificate error on mirror 1")
                target.write_bytes(b"ok-zip")
                return target

            try:
                sbr.download_verified = fake_download
                out = sbr.download_from_mirrors(
                    ["https://mirror1.example/a.zip", "https://mirror2.example/a.zip"],
                    dest,
                    None,
                )
                self.assertEqual(out, dest)
                self.assertEqual(dest.read_bytes(), b"ok-zip")
                self.assertEqual(len(calls), 2)
            finally:
                sbr.download_verified = orig


if __name__ == "__main__":
    unittest.main()
