# Guia de Empacotamento e Release Multiplataforma — DocTeX

Este documento descreve o fluxo oficial de empacotamento e publicação de releases do **DocTeX** (CLI `doctex` + Aplicativo Desktop Tauri v2) nos três sistemas operacionais: **macOS**, **Windows** e **Linux**.

---

## 1. Convenção de Nomenclatura Oficial (v1.0+)

- **Marca e Aplicativo Desktop:** `DocTeX` (`org.doctex.desktop`)
- **Executável oficial da CLI:** `doctex` (`doctex.exe` no Windows) — unificado exclusivamente na Etapa 3.3 (Issue #16), substituindo o nome histórico `tex2docx`.
- Os pacotes internos da biblioteca Rust (`core/ir`, `core/tex-runner`, etc.) permanecem estáveis para preservar contratos internos e compatibilidade de workspace.

---

## 2. Artefatos Produzidos por Release

| Plataforma | Aplicativo Desktop (Tauri v2) | Binário CLI (`doctex`) | Observações |
| --- | --- | --- | --- |
| **macOS** | `.dmg` universal (`arm64` + `x86_64`) | `doctex-cli-v<ver>-macos-universal.tar.gz` | Fora da App Store ([ADR 0001](adr/0001-core-architecture.md)), mínimo macOS 11.0 |
| **Windows** | Instalador `.msi` (WiX) e `.exe` (NSIS) | `doctex-cli-v<ver>-windows-x86_64.zip` | Instalação por usuário (`currentUser`) sem exigir admin |
| **Linux** | `.AppImage` e pacote `.deb` | `doctex-cli-v<ver>-linux-x86_64.tar.gz` | Seção `editors`, pacote Tudo-em-Um autocontido |
| **Integridade** | `SHA256SUMS.txt` | Incluído no mesmo `SHA256SUMS.txt` | Verificável com `sha256sum -c` / `shasum -a 256 -c` |

Cada pacote CLI inclui o binário `doctex`, os templates `.docx` de referência (`templates/`), o script `scripts/setup_tinytex.py` e o `README.md`.

### Instalador Desktop Tudo-em-Um (Zero Dependências Externas)
A partir da Issue #59, o workflow `.github/workflows/release.yml` executa `scripts/stage_bundled_runtime.py` antes do `cargo tauri build` para embutir em `desktop/src-tauri/resources/bundled` (nunca versionado no Git), com verificação criptográfica **SHA-256**:
- **Pandoc 3.15** (binário universal Mach-O no macOS via `lipo`, `pandoc.exe` no Windows, `pandoc` no Linux), detectado automaticamente por `find_pandoc()`.
- **TinyTeX** (distribuição comunitária completa com `LuaLaTeX`, `BibTeX`, `biber`, `dvisvgm`, `tcolorbox`, `pgf/tikz`, `fancyhdr`, `booktabs`, `xcolor` e `tlmgr`), extraído 100% offline em Rust puro na 1ª abertura do app (sem Python).
- **13 fontes CMU + Latin Modern Math** (`cmun*.otf` + `latinmodern-math.otf`), instaladas e normalizadas offline para o Word.
- **`THIRD-PARTY-LICENSES.txt`** com avisos de licença (DocTeX MIT, Pandoc GPL-2.0-or-later, TinyTeX/TeX Live e fontes CMU/LM).

---

## 3. Como Disparar um Release Oficial

O workflow [`.github/workflows/release.yml`](../.github/workflows/release.yml) automatiza todo o processo:

1. **Teste prévio sem publicar tag (recomendado):**
   - No GitHub → **Actions** → **DocTeX Release** → **Run workflow** (`workflow_dispatch`), informando a versão desejada (ex.: `0.1.0`).
   - Os artefatos e o `SHA256SUMS.txt` ficam disponíveis para download no artefato `doctex-release-bundle` do workflow.
2. **Release oficial por tag semântica:**
   - Atualize a versão em `core/Cargo.toml` (`[workspace.package].version`) e `desktop/src-tauri/tauri.conf.json` + `desktop/src-tauri/Cargo.toml`.
   - Crie e publique a tag:
     ```sh
     git tag -a v1.0.0 -m "Release DocTeX v1.0.0"
     git push origin v1.0.0
     ```
   - O workflow compila os 3 SOs, gera `SHA256SUMS.txt` e cria um **Draft Release** no GitHub Releases para revisão final antes da publicação.

### Assinatura e Notarização no macOS (Opcional)
Quando o repositório tiver configurados os secrets `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` e `APPLE_TEAM_ID`, o passo `cargo tauri build` assina e notariza automaticamente o `.dmg` universal. Sem esses secrets, o build gera o `.dmg` universal sem assinatura (adequado para testes internos).

---

## 4. Empacotamento Local da CLI

Para empacotar a CLI localmente em qualquer SO:

```sh
cd core
cargo build --release --locked --bin doctex
cd ..
python3 -B scripts/package_cli.py package \
  --binary core/target/release/doctex \
  --version 0.1.0 \
  --target macos-arm64 \
  --out-dir /tmp/doctex-dist
python3 -B scripts/package_cli.py checksums --dir /tmp/doctex-dist
```
