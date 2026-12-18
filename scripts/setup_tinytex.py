"""Instala TinyTeX-1 no perfil pessoal. Python 3.12+, sem módulos externos."""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, build_opener

# Origem dos hashes: https://api.github.com/repos/rstudio/tinytex-releases/releases/tags/v2026.12.04
VERSION = "v2026.12.04"
BASE = f"https://github.com/rstudio/tinytex-releases/releases/download/{VERSION}"
DIGESTS = {
    "darwin": "e2e921e6f5af4a49ff326c7082f82657228dda3fe6294187ee0177b88824b268",
    "linux-arm64": "ab5174fd70b58286c20861129026f9de0943fdc04705b6db9d18018e4e7e313a",
    "linux-x86_64": "13d4d59352f1a16c93bc982ac5c6d23f4b6b8f3c9b3f6399d7a75f28c0ead03f",
    "linuxmusl-x86_64": "241c42c97b14589e048cd4db99dfd07d3f74b2b373492eef6322e6337b988ed2",
    "windows": "2b2293bfbdf03557b5a680f32a6aaee7f35ec9653a776c4e215522b83155e8c0",
}


def target(system, arch, home, appdata, musl=False):
    arch = {"amd64": "x86_64", "aarch64": "arm64"}.get(arch.lower(), arch.lower())
    if arch in ("arm64", "x86_64"):
        if system == "Darwin":
            return "darwin", home / "Library/TinyTeX"
        if system == "Windows" and appdata and Path(appdata).is_absolute():
            return "windows", Path(appdata) / "TinyTeX"
        if system == "Linux":
            key = ("linuxmusl-" if musl else "linux-") + arch
            if key in DIGESTS:
                return key, home / ".TinyTeX"
    raise ValueError("plataforma, arquitetura ou diretório pessoal incompatível")


def asset(key):
    if key not in DIGESTS:
        raise ValueError("plataforma inválida")
    suffix = "exe" if key == "windows" else "tar.xz"
    return f"{BASE}/TinyTeX-1-{key}-{VERSION}.{suffix}"


class ReleaseRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        parts = urlsplit(newurl)
        if parts.scheme != "https" or parts.netloc not in {
            "github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"
        }:
            raise ValueError("redirecionamento de download recusado")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def verified_copy(source, path, expected):
    digest = hashlib.sha256()
    total = 0
    with path.open("xb") as out:
        while data := source.read(1024 * 1024):
            total += len(data)
            if total > 160 * 1024 * 1024:
                raise ValueError("download excede 160 MiB")
            digest.update(data)
            out.write(data)
    if digest.hexdigest() != expected:
        raise ValueError("SHA-256 incorreto, extração cancelada")


def install(key, destination):
    if not destination.is_absolute() or os.path.lexists(destination):
        raise ValueError(f"destino inválido ou já existente: {destination}")
    url = asset(key)
    destination.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=destination.parent) as tmp:
        stage = Path(tmp)
        archive = stage / url.rsplit("/", 1)[1]
        with build_opener(ReleaseRedirect()).open(url, timeout=60) as source:
            verified_copy(source, archive, DIGESTS[key])
        if key == "windows":
            subprocess.run([str(archive), "-y"], cwd=stage, shell=False, check=True, timeout=300)
        else:
            with tarfile.open(archive, "r:xz") as bundle:
                bundle.extractall(stage, filter="data")
        roots = [stage / name for name in (".TinyTeX", "TinyTeX", "texlive")
                 if (stage / name / "bin").is_dir()]
        if len(roots) != 1 or roots[0].is_symlink():
            raise ValueError("estrutura do TinyTeX inesperada")
        root = roots[0]
        engine = "lualatex.exe" if key == "windows" else "lualatex"
        if not any(p.is_file() for p in root.glob("bin/*/" + engine)):
            raise ValueError("LuaLaTeX ausente no pacote")
        if os.path.lexists(destination):
            raise ValueError("destino já existente")
        root.rename(destination)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true", help="mostra o plano sem rede ou gravação")
    args = parser.parse_args()
    musl = any(Path("/lib").glob("ld-musl-*.so.1")) if sys.platform == "linux" else False
    key, dest = target(platform.system(), platform.machine(), Path.home(), os.getenv("APPDATA"), musl)
    print(asset(key), DIGESTS[key], dest, sep="\n")
    if not args.dry_run:
        if sys.version_info < (3, 12):
            raise ValueError("use Python 3.12 ou superior para instalar")
        install(key, dest)
        print("TinyTeX instalado. Confira a distribuição ativa com tex2docx doctor.")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, tarfile.TarError, subprocess.SubprocessError) as error:
        sys.exit(f"Falha no setup do TinyTeX: {error}")
