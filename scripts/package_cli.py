"""Empacota o binário CLI `doctex` e gera checksums SHA-256 para releases multiplataforma.

Usa exclusivamente a biblioteca padrão do Python (3.11+).
"""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import re
import sys
import tarfile
import zipfile

VERSION_RE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.-]+)?$")
TARGET_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{2,64}$")


def normalize_version(raw: str) -> str:
    cleaned = raw.strip().lstrip("v")
    if not VERSION_RE.match(cleaned):
        raise ValueError(f"versão semântica inválida: '{raw}'")
    return cleaned


def validate_target(raw: str) -> str:
    cleaned = raw.strip().lower()
    if not TARGET_RE.match(cleaned):
        raise ValueError(f"target de plataforma inválido: '{raw}'")
    return cleaned


def archive_filename(version: str, target: str) -> str:
    ver = normalize_version(version)
    tgt = validate_target(target)
    ext = "zip" if "windows" in tgt else "tar.gz"
    return f"doctex-cli-v{ver}-{tgt}.{ext}"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        while chunk := fh.read(1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def collect_bundle_files(repo_root: Path, binary_path: Path) -> list[tuple[Path, str, bool]]:
    """Retorna lista ordenada de `(origem, caminho_relativo_no_pacote, executavel)`."""
    if not binary_path.is_file():
        raise FileNotFoundError(f"binário CLI não encontrado: '{binary_path}'")

    bin_name = "doctex.exe" if binary_path.suffix.lower() == ".exe" else "doctex"
    entries: list[tuple[Path, str, bool]] = [(binary_path, bin_name, True)]

    for rel in ("README.md", "LICENSE", "scripts/setup_tinytex.py"):
        candidate = repo_root / rel
        if candidate.is_file():
            entries.append((candidate, rel, False))

    templates_dir = repo_root / "templates"
    if templates_dir.is_dir():
        for tpl in sorted(templates_dir.glob("*.docx")):
            if tpl.is_file():
                entries.append((tpl, f"templates/{tpl.name}", False))

    return entries


def package_cli(
    repo_root: Path,
    binary_path: Path,
    version: str,
    target: str,
    out_dir: Path,
) -> Path:
    ver = normalize_version(version)
    tgt = validate_target(target)
    out_dir.mkdir(parents=True, exist_ok=True)
    archive_name = archive_filename(ver, tgt)
    archive_path = out_dir / archive_name
    root_folder = f"doctex-cli-v{ver}-{tgt}"
    entries = collect_bundle_files(repo_root, binary_path)

    if archive_name.endswith(".zip"):
        with zipfile.ZipFile(archive_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            for src, rel, _ in entries:
                zf.write(src, arcname=f"{root_folder}/{rel}")
    else:
        with tarfile.open(archive_path, "w:gz") as tf:
            for src, rel, is_exec in entries:
                info = tf.gettarinfo(src, arcname=f"{root_folder}/{rel}")
                info.uid = 0
                info.gid = 0
                info.uname = ""
                info.gname = ""
                info.mode = 0o755 if is_exec else 0o644
                with src.open("rb") as fh:
                    tf.addfile(info, fh)

    return archive_path


def write_checksums(artifacts_dir: Path, output_file: Path | None = None) -> Path:
    if not artifacts_dir.is_dir():
        raise FileNotFoundError(f"diretório de artefatos não encontrado: '{artifacts_dir}'")
    target_file = output_file or (artifacts_dir / "SHA256SUMS.txt")
    lines: list[str] = []
    for item in sorted(artifacts_dir.rglob("*")):
        if not item.is_file():
            continue
        if item.resolve() == target_file.resolve() or item.name == "SHA256SUMS.txt":
            continue
        rel = item.relative_to(artifacts_dir).as_posix()
        lines.append(f"{sha256_file(item)}  {rel}")
    if not lines:
        raise ValueError(f"nenhum artefato encontrado em '{artifacts_dir}' para gerar SHA256SUMS.txt")
    target_file.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return target_file


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    pkg = sub.add_parser("package", help="empacota o binário CLI `doctex`")
    pkg.add_argument("--binary", required=True, type=Path, help="caminho para o binário `doctex`")
    pkg.add_argument("--version", required=True, help="versão semântica (ex.: 0.1.0 ou v0.1.0)")
    pkg.add_argument("--target", required=True, help="identificador da plataforma (ex.: macos-universal)")
    pkg.add_argument("--out-dir", required=True, type=Path, help="diretório de saída do pacote")
    pkg.add_argument(
        "--repo-root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="raiz do repositório DocTeX",
    )

    sums = sub.add_parser("checksums", help="gera SHA256SUMS.txt para todos os artefatos de um diretório")
    sums.add_argument("--dir", required=True, type=Path, help="diretório contendo os artefatos")
    sums.add_argument("--out", type=Path, default=None, help="caminho de saída (padrão: <dir>/SHA256SUMS.txt)")

    args = parser.parse_args(argv)
    if args.command == "package":
        archive = package_cli(args.repo_root, args.binary, args.version, args.target, args.out_dir)
        print(f"{sha256_file(archive)}  {archive.name}")
        return 0

    if args.command == "checksums":
        out = write_checksums(args.dir, args.out)
        print(out)
        return 0

    return 2


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError) as err:
        sys.exit(f"Falha no empacotamento DocTeX: {err}")
