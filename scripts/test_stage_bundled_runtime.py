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


if __name__ == "__main__":
    unittest.main()
