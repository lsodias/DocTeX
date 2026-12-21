# Contribuindo com o DocTeX

Obrigado pelo interesse em contribuir com o **DocTeX** — um compilador open-source em Rust que converte documentos LaTeX (`.tex`) em Microsoft Word (`.docx`) nativo e editável com fidelidade visual 1:1 ao PDF gerado pelo `LuaLaTeX`.

> **Usando agente de IA** (**Antigravity**, **Claude Code**, **Codex**, etc.)? Leia também o protocolo em [AGENTS.md](AGENTS.md) — ele já contém todas as convenções, hotspots e comandos de validação.

---

## 1. Início Rápido em 3 Minutos (Contribuidor Externo via Fork)

Qualquer pessoa pode escolher uma [Issue aberta](https://github.com/lsodias/DocTeX/issues) (especialmente as marcadas com **`good first issue`** e **`help wanted`**) e começar imediatamente:

### Passo A — Escolha e reserve a Issue
1. Acesse as [Issues abertas](https://github.com/lsodias/DocTeX/issues) e filtre por `good first issue` ou pela sua trilha (`trilha:editorial`, `trilha:tex-corpus`, `trilha:qa-opc`, `trilha:desktop`).
2. Deixe um comentário rápido na Issue (ex.: *"Quero assumir esta issue!"*). Assim o mantenedor atribui a tarefa a você e evita duplicação de trabalho — mas você **já pode começar no seu fork imediatamente**, sem precisar esperar.

### Passo B — Faça o Fork e clone o repositório

**Opção 1 — Com GitHub CLI (`gh`):**
```bash
gh repo fork lsodias/DocTeX --clone
cd DocTeX
```

**Opção 2 — Pelo navegador + Git:**
1. Clique em **[Fork ↗](https://github.com/lsodias/DocTeX/fork)** para criar uma cópia na sua conta GitHub.
2. Clone o seu fork e adicione `upstream`:
```bash
git clone https://github.com/<seu-usuario>/DocTeX.git
cd DocTeX
git remote add upstream https://github.com/lsodias/DocTeX.git
git fetch upstream
```

*(Colaboradores com acesso direto ao repositório podem clonar `lsodias/DocTeX` e criar a branch diretamente a partir de `origin/main`.)*

### Passo C — Valide seu ambiente local
```bash
cd core
cargo run --locked --bin doctex -- doctor
cargo test --workspace --locked --no-fail-fast
```

Se todos os testes passarem, você está 100% pronto para codar!

---

## 2. Pré-requisitos do Ambiente

| Ferramenta | Obrigatória para | Instalação rápida |
| --- | --- | --- |
| **Rust** (`stable` + `rustfmt` + `clippy`) | Core e Desktop | [rustup.rs](https://rustup.rs) |
| **Pandoc** (`3.14+`) | Testes de integração e CLI | macOS: `brew install pandoc` • Windows: `winget install JohnMacFarlane.Pandoc` • Linux: pacote oficial `.deb` / `apt` |
| **LuaLaTeX + `dvisvgm`** | Compilação de `.tex` e gráficos | `python3 scripts/setup_tinytex.py` (instala TinyTeX enxuto automaticamente nos 3 SOs) ou TeX Live / MacTeX |
| **Bibliotecas GTK/WebKit** *(Linux)* | Apenas se alterar `desktop/` | `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev` |

> - A validação XML/OPC é **100% nativa em Rust** (`doctex validate` / `roxmltree`) e **não exige `xmllint`**.
> - **Dica para pastas sincronizadas (OneDrive / iCloud / Dropbox):** configure `build.target-dir` fora da pasta sincronizada em um arquivo local ignorado `.cargo/config.toml` para evitar conflitos durante compilações.

---

## 3. Mapa do Código e Molde de Referência (`M13`)

A arquitetura do DocTeX é **modular por família de elemento textual (`M01–M29`)**, especificada no [ADR 0003](docs/adr/0003-modular-elements-architecture.md) e rastreada em [docs/ELEMENTS_MATRIX.md](docs/ELEMENTS_MATRIX.md):

| Pasta / Arquivo | Papel |
| --- | --- |
| `schemas/ir-v1.schema.json` + `core/ir/src/model.rs` | IR v1 canônica (mudanças sempre **aditivas e retrocompatíveis** — label `hotspot:ir-schema`) |
| `core/tex-runner/` | Sandbox `LuaLaTeX`/`BibTeX`, parser de `.aux`/`.bbl`/`.log` e sonda de geometria |
| `core/graphics/` | Externalização vetorial paralela (TikZ, PGFPlots, PDF/EPS → SVG + PNG 2×) |
| `core/frontend-tex/src/elements/` | Parsers TeX → IR isolados por elemento |
| `core/math-omml/` | Tradutor nativo LaTeX Math → OMML (`m:oMath` / `m:oMathPara`) |
| `core/ooxml-emitter/src/elements/` | Emissores OOXML isolados por elemento + validador OPC Tier 0 (`validator.rs`) |
| `tests/elements/` | Micro-fixtures isoladas (10–50 linhas de `.tex`) para validar fidelidade 1:1 |
| `desktop/` | Aplicativo Desktop Tauri v2 (UI + comandos Rust consumindo `core/*`) |
| `website/` | Site oficial bilíngue (PT-BR e EN) publicado no GitHub Pages |

### Melhor exemplo para usar como molde
Antes de criar um novo módulo `Mxx`, abra os 4 arquivos do módulo **M13 (Callouts / `tcolorbox`)** — ele é enxuto e cobre o ciclo completo:
1. Parser TeX → IR: [`core/frontend-tex/src/elements/callouts.rs`](core/frontend-tex/src/elements/callouts.rs)
2. Emissor OOXML: [`core/ooxml-emitter/src/elements/callouts.rs`](core/ooxml-emitter/src/elements/callouts.rs)
3. Micro-fixture isolada: [`tests/elements/m13_callouts_tcolorbox/main.tex`](tests/elements/m13_callouts_tcolorbox/main.tex)
4. Contrato de aninhamento + validação OPC: [`core/ooxml-emitter/tests/nesting_contracts.rs`](core/ooxml-emitter/tests/nesting_contracts.rs)

---

## 4. Fluxo de Desenvolvimento em 5 Passos

1. **Sincronize com `main` e crie uma branch dedicada:**
   ```bash
   git fetch upstream   # ou origin, se tiver acesso direto
   git switch main && git pull --ff-only upstream main
   git switch -c feat/<numero-da-issue>-<slug-curto>
   # Exemplo: git switch -c feat/40-m15-listings
   ```
2. **Implemente de forma modular:**
   - Mantenha `core/frontend-tex/src/pandoc.rs` e `core/ooxml-emitter/src/document_xml.rs` como orquestradores enxutos (`hotspot:ooxml`); coloque a lógica específica em `elements/<modulo>.rs`.
   - Se adicionar campos novos na IR, atualize `schemas/ir-v1.schema.json`, `core/ir/src/model.rs` (com `#[serde(default)]`) e `core/ir/tests/`.
3. **Adicione micro-fixture e testes determinísticos:**
   - Crie `tests/elements/mXX_<slug>/main.tex` seguindo [tests/elements/README.md](tests/elements/README.md).
   - Teste a compilação real e valide o pacote gerado:
     ```bash
     cd core
     cargo run --locked --bin doctex -- compile ../tests/elements/mXX_<slug>/main.tex -o /tmp/mXX.docx --report-schema v2 --json
     cargo run --locked --bin doctex -- validate /tmp/mXX.docx --json
     ```
   - Atualize a linha correspondente em [docs/ELEMENTS_MATRIX.md](docs/ELEMENTS_MATRIX.md) (e `website/` com paridade PT-BR/EN se houver mudança visível de produto ou roadmap).
4. **Rode a checagem obrigatória antes do PR:**
   ```bash
   cd core
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked --no-fail-fast

   # Se você também alterou desktop/:
   cd ../desktop/src-tauri
   cargo test --locked --no-fail-fast
   ```
5. **Envie sua branch e abra o Pull Request:**
   ```bash
   git push -u origin HEAD
   ```
   - Abra o Pull Request contra `lsodias/DocTeX:main` (pode abrir como **Draft** enquanto finaliza).
   - Preencha o template de PR vinculando a Issue com `Closes #<N>`.
   - **Nota para contribuidores de 1ª viagem via fork:** por segurança do GitHub, os 6 checks automáticos (Ubuntu, macOS e Windows) aguardam um clique de liberação (*Approve and run*) do mantenedor. Assim que liberados e verdes, o PR passa por revisão e é integrado via *Squash and merge*.

---

## 5. Princípios de Qualidade & Segurança

- **Fidelidade 1:1 ao `.tex` por padrão:** sem `--profile`, o `.docx` deve espelhar margens, fontes, espaçamentos e numeração do PDF compilado pelo `LuaLaTeX`, mantendo tudo 100% editável no Word.
- **Multiplataforma:** todo código e teste deve rodar em **macOS, Windows e Linux** (evite caminhos absolutos ou ferramentas exclusivas de um único SO).
- **Segurança:** nunca versione credenciais, caches ou arquivos temporários (`.aux`, `.log`, `.synctex.gz`). Para reportar vulnerabilidades (XXE, ZIP slip/bomb, escape TeX), consulte [SECURITY.md](SECURITY.md).
- **Dúvidas ou ideias de arquitetura?** Abra um tópico em [GitHub Discussions](https://github.com/lsodias/DocTeX/discussions).
