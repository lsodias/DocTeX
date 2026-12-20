# Contribuindo com o DocTeX

Obrigado pelo interesse em contribuir com o **DocTeX** — um compilador open-source em Rust que converte documentos LaTeX (`.tex`) em Microsoft Word (`.docx`) nativo e editável com máxima fidelidade visual e estrutural ao PDF gerado pelo LaTeX.

> Colaboradores usando assistentes de IA (**Antigravity**, **Claude Code**, **Codex**, etc.) devem seguir também o protocolo permanente em [AGENTS.md](AGENTS.md).

---

## 1. Princípios do Projeto

- **Fidelidade 1:1 ao `.tex` por padrão:** sem `--profile`, o `.docx` deve espelhar a fonte, as margens, os espaçamentos e a estrutura do PDF compilado pelo `LuaLaTeX`, preservando documentos 100% editáveis e naturais no Word (sem distorcer escalas de fonte).
- **Multiplataforma:** todo código compartilhado e testes devem funcionar em **macOS, Windows e Linux**.
- **Arquitetura modular por elementos textuais:** cada recurso do LaTeX corresponde a um módulo catalogado em [docs/ELEMENTS_MATRIX.md](docs/ELEMENTS_MATRIX.md) e especificado no [ADR 0003](docs/adr/0003-modular-elements-architecture.md).
- **IR versionada e retrocompatível:** mudanças em `schemas/ir-v1.schema.json` devem ser aditivas e validadas em `core/ir`.

---

## 2. Configurando o Ambiente Local

### Pré-requisitos
- **Rust** (stable, com `rustfmt` e `clippy`)
- **TeX Live / MacTeX / TinyTeX** (com `lualatex` e `dvisvgm` — ou `python3 scripts/setup_tinytex.py`)
- **Pandoc** (`3.14+`)
- *(Opcional para `desktop/` no Linux: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`)*

> A validação XML/OPC é nativa em Rust (`doctex validate` / `roxmltree`) e **não exige `xmllint`** nos testes.

### Diagnóstico rápido
```bash
cd core
cargo run --locked --bin doctex -- doctor
cargo test --workspace --locked --no-fail-fast

# Se alterar o App Desktop Tauri v2:
cd ../desktop/src-tauri
cargo test --locked --no-fail-fast
```

> **Dica para pastas sincronizadas (OneDrive / iCloud / Dropbox):** configure `build.target-dir` fora da pasta sincronizada em um arquivo local ignorado `.cargo/config.toml` para evitar conflitos de sincronização durante compilações.

---

## 3. Como Adicionar ou Aprimorar um Módulo Textual (`Mxx`) em 5 Passos

1. **Escolha ou abra uma Issue (ou discuta ideias primeiro):** consulte [docs/ELEMENTS_MATRIX.md](docs/ELEMENTS_MATRIX.md), as [Issues abertas](https://github.com/lsodias/DocTeX/issues) ou proponha melhorias de arquitetura/estratégia em [GitHub Discussions](https://github.com/lsodias/DocTeX/discussions/categories/ideas). Comente na Issue antes de começar para evitar trabalho duplicado.
2. **Crie uma branch dedicada a partir da `main`:**
   ```bash
   git switch main && git pull --ff-only origin main
   git switch -c feat/<issue>-<modulo-slug>
   ```
3. **Implemente nos submódulos correspondentes:**
   - Se precisar de novo campo na IR: adicione de forma aditiva em `schemas/ir-v1.schema.json` e `core/ir/src/model.rs` (+ testes em `core/ir/tests/`).
   - Frontend TeX → IR: crie ou atualize o submódulo em `core/frontend-tex/src/elements/`.
   - Emissão OOXML: crie ou atualize o emissor em `core/ooxml-emitter/src/elements/`.
4. **Adicione micro-fixture isolada e testes:**
   - Crie uma micro-fixture em `tests/elements/<mXX-slug>/` (veja [tests/elements/README.md](tests/elements/README.md)).
   - Adicione testes determinísticos validando o XML/OPC gerado (e, quando aplicável, teste ponta a ponta comparando com o PDF do `LuaLaTeX`).
5. **Valide antes de abrir o Pull Request:**
   ```bash
   cd core
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked --no-fail-fast
   ```
   Abra um Pull Request preenchendo o template, vinculando a Issue (`Closes #<N>`) e acompanhando o CI nos 3 sistemas operacionais (`ubuntu-24.04`, `macos-latest`, `windows-latest`).

---

## 4. Segurança e Boas Práticas

- Nunca versione credenciais, caminhos absolutos da sua máquina, arquivos temporários (`.aux`, `.log`, `.synctex.gz`) ou caches de build.
- Para reportar vulnerabilidades de segurança (ex.: XXE, ZIP slip/bomb ou escape em comandos TeX), consulte [SECURITY.md](SECURITY.md).
