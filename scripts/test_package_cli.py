"""Testes unitários offline para `scripts/package_cli.py` (macOS, Linux e Windows)."""
from pathlib import Path
import tarfile
import tempfile
import unittest
import zipfile

import package_cli as pkg


class PackageCliTests(unittest.TestCase):
    def test_version_and_target_validation(self):
        self.assertEqual(pkg.normalize_version("v0.1.0"), "0.1.0")
        self.assertEqual(pkg.normalize_version("1.2.3-rc.1"), "1.2.3-rc.1")
        with self.assertRaises(ValueError):
            pkg.normalize_version("invalid")
        with self.assertRaises(ValueError):
            pkg.validate_target("../bad")

        self.assertEqual(
            pkg.archive_filename("v0.1.0", "macos-universal"),
            "doctex-cli-v0.1.0-macos-universal.tar.gz",
        )
        self.assertEqual(
            pkg.archive_filename("0.1.0", "windows-x86_64"),
            "doctex-cli-v0.1.0-windows-x86_64.zip",
        )

    def test_packages_unix_tar_gz_and_windows_zip_with_checksums(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            (root / "scripts").mkdir(parents=True)
            (root / "templates").mkdir(parents=True)
            (root / "README.md").write_text("# DocTeX\n", encoding="utf-8")
            (root / "scripts" / "setup_tinytex.py").write_text("print('ok')\n", encoding="utf-8")
            (root / "templates" / "abnt.docx").write_bytes(b"PK\x03\x04dummy")

            unix_bin = Path(tmp) / "doctex"
            unix_bin.write_bytes(b"#!/bin/sh\necho ok\n")
            win_bin = Path(tmp) / "doctex.exe"
            win_bin.write_bytes(b"MZdummy")

            out_dir = Path(tmp) / "dist"
            tar_path = pkg.package_cli(root, unix_bin, "v0.1.0", "linux-x86_64", out_dir)
            zip_path = pkg.package_cli(root, win_bin, "v0.1.0", "windows-x86_64", out_dir)

            with tarfile.open(tar_path, "r:gz") as tf:
                names = tf.getnames()
                self.assertIn("doctex-cli-v0.1.0-linux-x86_64/doctex", names)
                self.assertIn("doctex-cli-v0.1.0-linux-x86_64/templates/abnt.docx", names)
                bin_info = tf.getmember("doctex-cli-v0.1.0-linux-x86_64/doctex")
                self.assertEqual(bin_info.mode, 0o755)

            with zipfile.ZipFile(zip_path, "r") as zf:
                names = zf.namelist()
                self.assertIn("doctex-cli-v0.1.0-windows-x86_64/doctex.exe", names)
                self.assertIn("doctex-cli-v0.1.0-windows-x86_64/scripts/setup_tinytex.py", names)

            sums_path = pkg.write_checksums(out_dir)
            lines = sums_path.read_text(encoding="utf-8").strip().splitlines()
            self.assertEqual(len(lines), 2)
            self.assertTrue(any(tar_path.name in line for line in lines))
            self.assertTrue(any(zip_path.name in line for line in lines))
            for line in lines:
                digest, _ = line.split("  ", 1)
                self.assertEqual(len(digest), 64)


if __name__ == "__main__":
    unittest.main()
