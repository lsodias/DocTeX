"""Prepara o runtime Tudo-em-Um (Pandoc + TinyTeX + 13 fontes CMU) com verificação SHA-256.

Uso:
  python3 -B scripts/stage_bundled_runtime.py plan --platform macos-universal
  python3 -B scripts/stage_bundled_runtime.py stage --platform linux-x86_64 --out desktop/src-tauri/resources/bundled
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener
import zipfile

PANDOC_VERSION = "3.15"
TINYTEX_VERSION = "v2026.12.04"

GITHUB_ALLOWED_HOSTS = {
    "github.com",
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
}

PANDOC_ASSETS: dict[str, dict[str, str]] = {
    "macos-arm64": {
        "url": f"https://github.com/jgm/pandoc/releases/download/{PANDOC_VERSION}/pandoc-{PANDOC_VERSION}-arm64-macOS.zip",
        "sha256": "71b87dae3a842e217588afcc2a263562eed7e97c262b15793721d7a687f17903",
        "archive": "zip",
        "binary": "pandoc",
    },
    "macos-x86_64": {
        "url": f"https://github.com/jgm/pandoc/releases/download/{PANDOC_VERSION}/pandoc-{PANDOC_VERSION}-x86_64-macOS.zip",
        "sha256": "90e0c66d00fb4dd2333c11d26498f57093548a68e58a1d0f5ffe874dd8624ca8",
        "archive": "zip",
        "binary": "pandoc",
    },
    "linux-x86_64": {
        "url": f"https://github.com/jgm/pandoc/releases/download/{PANDOC_VERSION}/pandoc-{PANDOC_VERSION}-linux-amd64.tar.gz",
        "sha256": "b1b952cf00581713d9141f571b1855bc40fc766061ea97e51bba6f48efa0ddac",
        "archive": "tar.gz",
        "binary": "pandoc",
    },
    "windows-x86_64": {
        "url": f"https://github.com/jgm/pandoc/releases/download/{PANDOC_VERSION}/pandoc-{PANDOC_VERSION}-windows-x86_64.zip",
        "sha256": "e2a4ef90759932b574f4e4afcf624b7f8b9b14cbba8744e86266a9096d351247",
        "archive": "zip",
        "binary": "pandoc.exe",
    },
}

# Pacote comunitário completo do TinyTeX (inclui LuaLaTeX, BibTeX, biber, dvisvgm, tcolorbox, TikZ/pgf, fancyhdr, booktabs, xcolor)
TINYTEX_ASSETS: dict[str, dict[str, str]] = {
    "macos-universal": {
        "url": f"https://github.com/rstudio/tinytex-releases/releases/download/{TINYTEX_VERSION}/TinyTeX-darwin-{TINYTEX_VERSION}.tar.xz",
        "sha256": "c6b2be2473875aca88d46377b02747ec894e74622179c47c5211841be5be6e73",
        "target_name": "tinytex.tar.xz",
    },
    "linux-x86_64": {
        "url": f"https://github.com/rstudio/tinytex-releases/releases/download/{TINYTEX_VERSION}/TinyTeX-linux-x86_64-{TINYTEX_VERSION}.tar.xz",
        "sha256": "4623bb08cc7f7e591005d057f926d88b037bc8693222eb577140122a5a6058ea",
        "target_name": "tinytex.tar.xz",
    },
    "windows-x86_64": {
        "url": f"https://github.com/rstudio/tinytex-releases/releases/download/{TINYTEX_VERSION}/TinyTeX-windows-{TINYTEX_VERSION}.exe",
        "sha256": "4637f6112755e605ff26c2144e64b3e2642148d9d294838e493ab812c047811b",
        "target_name": "tinytex.exe",
    },
}

FONT_SOURCES: dict[str, list[str]] = {
    "cm-unicode": [
        "https://ctan.math.illinois.edu/fonts/cm-unicode.zip",
        "https://mirrors.mit.edu/CTAN/fonts/cm-unicode.zip",
        "https://ftp.fau.de/ctan/fonts/cm-unicode.zip",
        "https://mirrors.ctan.org/fonts/cm-unicode.zip",
    ],
    "lm-math": [
        "https://ctan.math.illinois.edu/fonts/lm-math.zip",
        "https://mirrors.mit.edu/CTAN/fonts/lm-math.zip",
        "https://ftp.fau.de/ctan/fonts/lm-math.zip",
        "https://mirrors.ctan.org/fonts/lm-math.zip",
    ],
}

CANONICAL_FONT_SHA256: dict[str, str] = {
    "cmunrm.otf": "5089693f81ed5b83435be7167bf2f93c2608ce92fb3a7e13f6be238a733c38f2",
    "cmunbx.otf": "e956d496776533b0ca1b6e1acaeac896b81b81b908667cbf49840048ed16bd0c",
    "cmunti.otf": "fc38ce9ea06e49bda118a8be9f053791d043a547c248ae30c9e4fad956de3267",
    "cmunbi.otf": "690cc3c1511a98e79f5bde8a58868405160da1b7d99f3482324c6a915b496b02",
    "cmuntt.otf": "f4302554e94621459f33526dca714e7f9d537128b37556741568ae7115b252b5",
    "cmuntb.otf": "51cafc61d575ca03cdae46fbcb455b90b8d16c1e73745e4eae1efeefcc877dc0",
    "cmunit.otf": "140bf950cbf4addac395367990117c8e6f327526fef64bf1512928744cde0289",
    "cmuntx.otf": "de9a8ff2a27fa20e3520ebb4aea4099824a484f3f386cf7d9c8c3e826155e5d6",
    "cmunss.otf": "a0e41b8611156eed280c3a730ddcf03c35090fb03efc9413bbe2b1e2915de95b",
    "cmunsx.otf": "5d3a5b51898be3279b28734ac135dc89f4971dc7be1215981eff3fa9f66300da",
    "cmunsi.otf": "73dfa3be33c4a93abe44753f2d622b1eade86a43eb5a76331095e928b329c34f",
    "cmunso.otf": "b14e795c2592381e899b79e9a97f6147062e173cc10a172b91e08d225bde7b10",
    "latinmodern-math.otf": "6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f",
}

SUPPORTED_PLATFORMS = ("macos-universal", "linux-x86_64", "windows-x86_64")
MAX_ARCHIVE_BYTES = 350 * 1024 * 1024


class SecureRedirectHandler(HTTPRedirectHandler):
    def __init__(self, allowed_hosts: set[str] | None):
        super().__init__()
        self.allowed_hosts = allowed_hosts

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        parts = urlsplit(newurl)
        if parts.scheme != "https":
            raise ValueError(f"redirecionamento não-HTTPS recusado: {newurl}")
        if self.allowed_hosts is not None and parts.netloc not in self.allowed_hosts:
            raise ValueError(f"host de redirecionamento não permitido: {parts.netloc}")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        while chunk := fh.read(1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def download_verified(
    url: str,
    dest: Path,
    expected_sha256: str | None,
    *,
    allowed_hosts: set[str] | None = GITHUB_ALLOWED_HOSTS,
    timeout: int = 120,
) -> Path:
    parts = urlsplit(url)
    if parts.scheme != "https":
        raise ValueError(f"somente URLs HTTPS são permitidas: {url}")
    if allowed_hosts is not None and parts.netloc not in allowed_hosts:
        raise ValueError(f"host não permitido: {parts.netloc}")

    opener = build_opener(SecureRedirectHandler(allowed_hosts))
    req = Request(url, headers={"User-Agent": "DocTeX-Release-Stager/1.0"})
    digest = hashlib.sha256()
    total = 0

    with opener.open(req, timeout=timeout) as resp, dest.open("wb") as out:
        while chunk := resp.read(1024 * 1024):
            total += len(chunk)
            if total > MAX_ARCHIVE_BYTES:
                raise ValueError(f"download excede o limite de {MAX_ARCHIVE_BYTES} bytes: {url}")
            digest.update(chunk)
            out.write(chunk)

    actual = digest.hexdigest()
    if expected_sha256 is not None and actual != expected_sha256:
        dest.unlink(missing_ok=True)
        raise ValueError(
            f"SHA-256 inválido para {url}: esperado {expected_sha256}, obtido {actual}"
        )
    return dest


def download_from_mirrors(
    urls: list[str],
    dest: Path,
    expected_sha256: str | None,
    *,
    allowed_hosts: set[str] | None = None,
    timeout: int = 120,
) -> Path:
    errors: list[str] = []
    for url in urls:
        try:
            return download_verified(
                url,
                dest,
                expected_sha256,
                allowed_hosts=allowed_hosts,
                timeout=timeout,
            )
        except Exception as exc:
            dest.unlink(missing_ok=True)
            errors.append(f"{url}: {exc}")
    raise RuntimeError(
        "falha ao baixar de todos os espelhos HTTPS configurados:\n  - " + "\n  - ".join(errors)
    )


def extract_pandoc_binary(archive_path: Path, archive_kind: str, binary_name: str, dest: Path) -> Path:
    if archive_kind == "zip":
        with zipfile.ZipFile(archive_path) as zf:
            matches = [
                info
                for info in zf.infolist()
                if not info.is_dir() and Path(info.filename).name == binary_name
            ]
            if len(matches) != 1:
                raise ValueError(
                    f"esperado exatamente 1 '{binary_name}' em {archive_path.name}, encontrados {len(matches)}"
                )
            with zf.open(matches[0]) as src, dest.open("wb") as out:
                shutil.copyfileobj(src, out)
    elif archive_kind == "tar.gz":
        with tarfile.open(archive_path, "r:gz") as tf:
            matches = [
                m for m in tf.getmembers() if m.isfile() and Path(m.name).name == binary_name
            ]
            if len(matches) != 1:
                raise ValueError(
                    f"esperado exatamente 1 '{binary_name}' em {archive_path.name}, encontrados {len(matches)}"
                )
            src = tf.extractfile(matches[0])
            if src is None:
                raise ValueError(f"não foi possível extrair '{binary_name}'")
            with src, dest.open("wb") as out:
                shutil.copyfileobj(src, out)
    else:
        raise ValueError(f"formato de arquivo não suportado: {archive_kind}")

    if not binary_name.endswith(".exe"):
        dest.chmod(dest.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return dest


def extract_verified_fonts_from_zips(zip_paths: list[Path], fonts_out_dir: Path) -> list[str]:
    fonts_out_dir.mkdir(parents=True, exist_ok=True)
    extracted: dict[str, Path] = {}

    for zpath in zip_paths:
        with zipfile.ZipFile(zpath) as zf:
            for info in zf.infolist():
                if info.is_dir():
                    continue
                fname = Path(info.filename).name
                expected = CANONICAL_FONT_SHA256.get(fname)
                if expected is None or fname in extracted:
                    continue
                raw = zf.read(info)
                actual = hashlib.sha256(raw).hexdigest()
                if actual != expected:
                    raise ValueError(
                        f"SHA-256 inválido para fonte '{fname}': esperado {expected}, obtido {actual}"
                    )
                out_file = fonts_out_dir / fname
                out_file.write_bytes(raw)
                extracted[fname] = out_file

    missing = sorted(set(CANONICAL_FONT_SHA256) - set(extracted))
    if missing:
        raise ValueError(f"fontes canônicas ausentes nos pacotes baixados: {', '.join(missing)}")
    return sorted(extracted)


def build_plan(platform: str) -> dict:
    if platform not in SUPPORTED_PLATFORMS:
        raise ValueError(
            f"plataforma '{platform}' inválida; suportadas: {', '.join(SUPPORTED_PLATFORMS)}"
        )
    pandoc_keys = (
        ["macos-arm64", "macos-x86_64"] if platform == "macos-universal" else [platform]
    )
    return {
        "platform": platform,
        "pandoc_version": PANDOC_VERSION,
        "tinytex_version": TINYTEX_VERSION,
        "pandoc_sources": [PANDOC_ASSETS[k] for k in pandoc_keys],
        "tinytex_source": TINYTEX_ASSETS[platform],
        "font_sources": FONT_SOURCES,
        "canonical_fonts_count": len(CANONICAL_FONT_SHA256),
    }


def stage_runtime(platform: str, out_dir: Path, *, skip_fonts: bool = False) -> dict:
    plan = build_plan(platform)
    out_dir.mkdir(parents=True, exist_ok=True)

    with TemporaryDirectory(prefix="doctex-stage-") as tmp:
        stage = Path(tmp)

        # 1. Pandoc
        if platform == "macos-universal":
            arm_spec = PANDOC_ASSETS["macos-arm64"]
            x64_spec = PANDOC_ASSETS["macos-x86_64"]
            arm_zip = download_verified(arm_spec["url"], stage / "pandoc-arm64.zip", arm_spec["sha256"])
            x64_zip = download_verified(x64_spec["url"], stage / "pandoc-x86_64.zip", x64_spec["sha256"])
            arm_bin = extract_pandoc_binary(arm_zip, "zip", "pandoc", stage / "pandoc-arm64")
            x64_bin = extract_pandoc_binary(x64_zip, "zip", "pandoc", stage / "pandoc-x86_64")
            final_pandoc = out_dir / "pandoc"
            subprocess.run(
                ["lipo", "-create", str(arm_bin), str(x64_bin), "-output", str(final_pandoc)],
                check=True,
            )
            final_pandoc.chmod(0o755)
        else:
            spec = PANDOC_ASSETS[platform]
            ext = "zip" if spec["archive"] == "zip" else "tar.gz"
            arc = download_verified(spec["url"], stage / f"pandoc.{ext}", spec["sha256"])
            final_pandoc = extract_pandoc_binary(
                arc, spec["archive"], spec["binary"], out_dir / spec["binary"]
            )

        # 2. TinyTeX (arquivo intacto verificado por SHA-256 para extração offline pelo app)
        tt_spec = TINYTEX_ASSETS[platform]
        final_tinytex = out_dir / tt_spec["target_name"]
        download_verified(tt_spec["url"], final_tinytex, tt_spec["sha256"])

        # 3. Fontes CMU + Latin Modern Math (verificação SHA-256 por arquivo .otf, com fallback de espelhos CTAN)
        staged_fonts: list[str] = []
        if not skip_fonts:
            font_zips = []
            for key, urls in FONT_SOURCES.items():
                zdest = stage / f"{key}.zip"
                download_from_mirrors(urls, zdest, None, allowed_hosts=None, timeout=120)
                font_zips.append(zdest)
            staged_fonts = extract_verified_fonts_from_zips(font_zips, out_dir / "fonts")

        manifest = {
            "platform": platform,
            "pandoc_version": PANDOC_VERSION,
            "pandoc_file": final_pandoc.name,
            "pandoc_bytes": final_pandoc.stat().st_size,
            "tinytex_version": TINYTEX_VERSION,
            "tinytex_file": final_tinytex.name,
            "tinytex_bytes": final_tinytex.stat().st_size,
            "fonts_count": len(staged_fonts),
            "fonts": staged_fonts,
        }
        (out_dir / "bundle-manifest.json").write_text(
            json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
        return manifest


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Staging do runtime Tudo-em-Um do DocTeX")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_plan = sub.add_parser("plan", help="Imprime plano verificado (sem rede)")
    p_plan.add_argument("--platform", choices=SUPPORTED_PLATFORMS, required=True)

    p_stage = sub.add_parser("stage", help="Baixa, valida SHA-256 e prepara recursos embutidos")
    p_stage.add_argument("--platform", choices=SUPPORTED_PLATFORMS, required=True)
    p_stage.add_argument("--out", required=True, help="Diretório de saída (ex.: desktop/src-tauri/resources/bundled)")
    p_stage.add_argument("--skip-fonts", action="store_true", help="Pula download das 13 fontes CMU/LM")

    args = parser.parse_args(argv)
    if args.cmd == "plan":
        print(json.dumps(build_plan(args.platform), indent=2, ensure_ascii=False))
        return 0

    manifest = stage_runtime(args.platform, Path(args.out), skip_fonts=args.skip_fonts)
    print(json.dumps(manifest, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
