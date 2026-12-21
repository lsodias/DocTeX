# Protocolo de Desenvolvimento e Continuidade do DocTeX

Este arquivo é a **fonte única de verdade** para todos os colaboradores e agentes
de desenvolvimento (**Antigravity**, **Claude Code**, **Codex** e demais assistentes)
que atuam no repositório open-source `lsodias/DocTeX`.

- Comunique-se em **português brasileiro**.
- Preserve o histórico Git e o compilador existente (`doctex`).
- O GitHub `lsodias/DocTeX` é a referência central (público sob licença MIT por
  decisão do proprietário `@lsodias`). Nunca publique credenciais nem dados pessoais.

---

## 1. Antes de iniciar qualquer tarefa

1. **Verifique o checkout local:** execute `pwd`, `git rev-parse --show-toplevel`,
   `git remote -v` e `git status -sb`. Evite edições simultâneas do mesmo checkout em
   máquinas sincronizadas por nuvem (OneDrive, iCloud, Dropbox).
2. **Sincronize e inspecione o trabalho da equipe:** execute:
   - `git fetch origin`
   - `git branch -avv`
   - `git log --left-right --oneline main...origin/main`
   - `gh issue list --state open`
   - `gh pr list --state open`
   Identifique sempre alterações e branches abertas de outros colaboradores antes de editar.
3. **Alinhe o escopo via Issue:** antes de implementar, garanta que exista uma Issue
   atribuída ao responsável (`Assignee`) com o label da trilha correspondente
   (`trilha:editorial`, `trilha:qa-opc`, `trilha:tex-corpus`, `trilha:desktop`),
   evitando duplicação de trabalho entre agentes.
4. **Atualize a `main` com segurança:** preserve alterações locais e commits não publicados.
   Com árvore limpa e sem divergência na `main` local, execute `git switch main` e
   `git pull --ff-only origin main`. Em caso de conflito, investigue antes de prosseguir.
   **Nunca sobrescreva silenciosamente o trabalho de outro colaborador.**
   *(Contribuidores externos trabalhando a partir de um **fork**: sincronize `main` a
   partir de `upstream` (`https://github.com/lsodias/DocTeX.git`), publique a branch no
   seu `origin` e abra o Pull Request contra `lsodias/DocTeX:main`.)*
5. **Crie uma branch dedicada por tarefa:** nunca desenvolva diretamente na `main`.
   Use a convenção `<tipo>/<issue>-<slug>` (ou `<tipo>/<slug>` quando não houver issue):
   - Exemplos: `feat/12-xcolor-longtable`, `feat/14-opc-validator`, `fix/18-template-zip`,
     `docs/6-adr-wordcraft`, `chore/governanca-equipe`.

---

## 2. Organização em Trilhas Paralelas e Hotspots

Para escalar o desenvolvimento simultâneo com mínimo conflito de merge, priorize
a divisão por trilha/domínio:

| Trilha | Label | Escopo principal |
| --- | --- | --- |
| **Editorial & Relatórios** | `trilha:editorial` | `core/frontend-tex/src/elements/`, `core/graphics`, `core/ooxml-emitter/src/elements/`, `templates/`, `tests/elements/` |
| **Qualidade, OPC & Segurança** | `trilha:qa-opc` | Validador XML/OPC nativo, `core/ooxml-emitter/src/template.rs`, `tests/validators/`, `.github/workflows/` |
| **Motor TeX, Math & Corpus** | `trilha:tex-corpus` | `core/tex-runner`, `core/math-omml`, `scripts/`, `tests/corpus/` |
| **Desktop & Distribuição** | `trilha:desktop` | `desktop/` (Tauri v2) e scripts de empacotamento |

### Regras para arquivos quentes (*hotspots*)
Coordene previamente na Issue (e adicione o label `hotspot:*`) antes de alterar:
- **`hotspot:ir-schema`** — `schemas/ir-v1.schema.json` e `core/ir/src/model.rs`: mudanças devem ser **aditivas e retrocompatíveis** com a IR v1, preferencialmente integradas em PR curto antes que outras trilhas dependam delas.
- **`hotspot:ooxml`** — `core/ooxml-emitter/src/document_xml.rs` e `core/frontend-tex/src/pandoc.rs`: mantidos como orquestradores enxutos; novos elementos textuais (`M01–M29`, ADR 0003) devem viver em submódulos dedicados sob `elements/`.
- **`hotspot:cargo-deps`** — `core/Cargo.toml` e `core/Cargo.lock`: novas dependências devem ser justificadas na Issue/PR e vir de crates maduros no `crates.io` (evite dependências Git instáveis pré-`1.0`).

---

## 3. Durante o desenvolvimento

- Consulte `README.md`, `docs/ARCHITECTURE.md`, `docs/ROADMAP.md`, `docs/ELEMENTS_MATRIX.md` e `docs/adr/` (em especial o ADR 0003 para modularização por elementos textuais).
  Separe o que está planejado do que já foi implementado e validado.
- Preserve a IR versionada em `schemas/ir-v1.schema.json` e o isolamento entre
  `ir`, `tex-runner`, `graphics`, `frontend-tex`, `math-omml`, `ooxml-emitter` e `cli`.
  O executável oficial da CLI é `doctex`.
- Preserve funcionalidades existentes e a compatibilidade multiplataforma
  (**macOS, Windows e Linux**).
- Evite caminhos absolutos e dependências específicas de um único computador no código
  compartilhado. Em checkouts dentro de pastas sincronizadas em nuvem (ex.: OneDrive),
  configure `build.target-dir` fora da pasta sincronizada no arquivo local ignorado
  `.cargo/config.toml` e valide com `cargo metadata --locked --no-deps --format-version 1`
  em `core/`. Nunca versione caches, saídas temporárias nem configurações pessoais.
- Adicione testes automatizados para novas funcionalidades e regressões (preferindo
  testes determinísticos que rodem nos 3 SOs) e atualize a documentação técnica afetada.
- **Atualização obrigatória do site oficial (`website/`):** sempre que houver qualquer
  alteração relevante, novidade de produto, ajuste de arquitetura/instalação, release
  ou Issue concluída, **atualize o site oficial** (`website/index.html`, `website/app.js`
  com paridade 100% **PT-BR e EN**, `website/styles.css` e mídia/capturas quando aplicável)
  no mesmo PR (ou em PR imediato de fechamento) para manter `https://lsodias.github.io/DocTeX/`
  sempre sincronizado com o estado real do DocTeX.
- Sem autorização expressa do proprietário, **nunca** execute `git push --force`,
  `git reset --hard` ou exclusão de arquivos/branches importantes.

---

## 4. Validação, revisão e entrega

1. **Revisão local e qualidade obrigatória:**
   - Confira `git status`, `git diff` e `git diff --check`.
   - Em `core/`, execute:
     - `cargo fmt --all -- --check`
     - `cargo clippy --workspace --all-targets --locked -- -D warnings`
     - `cargo test --workspace --locked --no-fail-fast` (ou os alvos suportados no SO atual)
2. **Diagnóstico de ambiente e DOCX:**
   - Quando aplicável, execute `bash scripts/doctor.sh` (macOS/Linux) e
     `cargo run --locked --bin doctex -- doctor` em `core/`.
   - Valide os `.docx` gerados em diretório temporário (integridade ZIP, XML,
     relacionamentos, campos `SEQ`/`REF`/`TOC` e mídia). Para mudanças de layout,
     compare com os PDFs de referência e verifique abertura/atualização (`F9`) no Word.
     Relate explicitamente qualquer verificação que não pôde ser executada.
3. **Commit e Pull Request:**
   - Adicione somente os arquivos da tarefa e revise `git diff --cached`.
   - Crie commits descritivos em **português** e publique com `git push -u origin HEAD`.
   - Abra um **pull request em rascunho (`--draft`)** para `main` preenchendo o
     template de PR (Issue vinculada, resumo, trilha, testes, atualização do site `website/` e limitações).
   - Mantenha a branch atualizada com `origin/main` se houver mudanças concorrentes.
4. **CI e integração:**
   - Acompanhe o GitHub Actions até a conclusão nos **três sistemas operacionais**
     (`ubuntu-24.04`, `macos-latest`, `windows-latest`). Corrija falhas introduzidas
     pela tarefa e repita a validação.
   - Com os 3 checks verdes, apresente relatório resumido (resultados, limitações e
     link do PR) e **aguarde autorização explícita do proprietário (`@lsodias`) para
     integrar à `main`** (squash merge).
