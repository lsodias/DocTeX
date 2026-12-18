"""Testes locais do plano de instalação sem rede nem instalação do TeX."""
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import hashlib
import tarfile

import setup_tinytex as setup


class SetupTests(unittest.TestCase):
    def test_platforms(self):
        home = Path.cwd()
        for system, arch, key, folder in [
            ("Linux", "aarch64", "linux-arm64", ".TinyTeX"),
            ("Linux", "x86_64", "linux-x86_64", ".TinyTeX"),
            ("Darwin", "arm64", "darwin", "Library/TinyTeX"),
            ("Windows", "AMD64", "windows", "TinyTeX"),
        ]:
            self.assertEqual(setup.target(system, arch, home, home), (key, home / folder))
            self.assertTrue(setup.asset(key).startswith(setup.BASE + "/TinyTeX-1-"))
            self.assertEqual(len(bytes.fromhex(setup.DIGESTS[key])), 32)
        with self.assertRaises(ValueError):
            setup.asset("../other")

    def test_redirects(self):
        for url in ("http://github.com/file", "https://github.com.example.org/file",
                    "https://github.com@evil.invalid/x", "file:///tmp/file"):
            with self.assertRaises(ValueError):
                setup.ReleaseRedirect().redirect_request(None, None, 302, "", {}, url)

    @unittest.skipUnless(hasattr(tarfile, "data_filter"), "requer filtro seguro do tarfile")
    def test_portable_extraction_without_network(self):
        data = io.BytesIO()
        with tarfile.open(fileobj=data, mode="w:xz") as archive:
            info = tarfile.TarInfo(".TinyTeX/bin/x86_64-linux/lualatex")
            info.size = 4
            archive.addfile(info, io.BytesIO(b"mock"))
        digest = hashlib.sha256(data.getvalue()).hexdigest()
        data.seek(0)
        with tempfile.TemporaryDirectory() as tmp, patch.object(setup, "build_opener") as opener:
            opener.return_value.open.return_value = data
            dest = Path(tmp) / ".TinyTeX"
            with patch.dict(setup.DIGESTS, {"linux-x86_64": digest}):
                setup.install("linux-x86_64", dest)
            self.assertEqual((dest / "bin/x86_64-linux/lualatex").read_bytes(), b"mock")

    def test_checksum_and_existing_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                setup.verified_copy(io.BytesIO(b"bad"), path / "bad", "0" * 64)
            setup.verified_copy(io.BytesIO(b"abc"), path / "good",
                                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
            with self.assertRaisesRegex(ValueError, "existente"):
                setup.install("windows", path)


if __name__ == "__main__":
    unittest.main()
