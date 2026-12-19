# ADR 0002 — Sugestões Incorporáveis do WordCraft e Matriz de Parâmetros (V2)

- **Status:** Proposta refinada em auto-melhoria multiagente (branch `codex/sugestoes-wordcraft`)
- **Contexto:** O repositório [`storytold/wordcraft`](https://github.com/storytold/wordcraft) é uma reimplementação *clean-room* em Rust puro de um processador de texto compatível com Microsoft Word (licença dual MIT/Apache-2.0, com restrições de marca em `LICENSE-brand.txt`). Este documento define o que pode ser incorporado ou adaptado ao **DocTeX** — preservando a [ADR 0001](0001-core-architecture.md) e a IR Canônica v1 ([`schemas/ir-v1.schema.json`](../../schemas/ir-v1.schema.json)) — e estabelece parâmetros mensuráveis de integração, validação, segurança e CI multiplataforma.
- **Alinhamento com o estado atual (`main`):** O núcleo já conta com `trait TexFrontend` plugável, expansor de macros LaTeX, sonda de layout no `LuaLaTeX`, externalização TikZ (`dvisvgm` + `resvg`), `math-omml` e `ooxml-emitter`. O PR #5 em andamento (`codex/relatorios-estrutura-toc-fancyhdr`) adiciona capítulos, quebras de página, TOC/LOF/LOT e `fancyhdr`; as frentes abaixo complementam esse trabalho e explicitam o sequenciamento adequado.
- **Garantia sobre a IR v1:** Nenhuma frente desta ADR altera `schemas/ir-v1.schema.json` (`additionalProperties: false` preservado integralmente). Toda resolução de fontes, hardening de template e validação OPC fica confinada ao emissor, ao validador e à CLI.

---

## 1. Diagnóstico Comparativo: WordCraft vs. DocTeX

| Aspecto | WordCraft (`storytold/wordcraft`) | DocTeX (`core/`) | Decisão Arquitetural |
| --- | --- | --- | --- |
| **Foco** | Editor completo compatível com Word (GUI `egui`, WASM, CLI, MCP) | Compilador `.tex -> .docx` com `LuaLaTeX` como *ground truth* | Complementares; manter separação de responsabilidades |
| **Distribuição Rust** | Workspace interno + `storytold/craft-libs` via Git (fora do `crates.io`, pré-`1.0`) | Workspace Rust MIT com `Cargo.lock` reprodutível | **Vetado** importar crates do WordCraft via Git no `core/` |
| **CLI Headless** | `wordcraft-cli` (`convert`, `render`, `inspect`, `run`, `mcp`) | `tex2docx` (`compile`, `inspect`, `doctor`, `generate-templates`, `install-fonts`) | Integrar **exclusivamente como subprocesso opcional** |
| **Validação `.docx`** | Leitura/escrita Transitional e Strict + renderização própria para PDF/PNG | ZIP + `xmllint --noout` (bloqueia `math-omml` e `ooxml-emitter` no Windows CI) | **Prioridade 1:** validador XML/OPC nativo em Rust puro + Tier 1 opcional via `wordcraft-cli` |
| **OMML e Campos** | OMML (OpenType MATH), `TOC`, `SEQ`, `REF` (em evolução ativa pré-`1.0`) | `core/math-omml` próprio + `SEQ`/`Bookmark`/`REF` alimentados pelo `.aux` | Manter motor próprio do DocTeX; usar WordCraft só como leitor/oráculo secundário |
| **Fontes e Layout** | `skrifa` + `rustybuzz` + substituição métrica + `krilla` (`craft-pdf`) | Sonda de layout TeX + `CMU`/`Latin Modern` com fallback básico | Adotar tabela estática determinística de substituição métrica (sem `skrifa` na fase inicial) |

---

## 2. Escopo da Proposta (Frentes Prioritárias e Limites)

### Frente A — Integração Externa Opcional via `wordcraft-cli` (Subprocesso Desacoplado)
Consumir `wordcraft-cli` exclusivamente como **ferramenta externa opcional** (nunca obrigatória no runtime do usuário nem no Tier 0), seguindo a ordem de precedência `--wordcraft-bin` > `WORDCRAFT_CLI_BIN` > `PATH` (tratando `.exe` no Windows e caminhos com espaços) e reportando disponibilidade opcional no `tex2docx doctor` sem falhar o diagnóstico quando ausente:
1. **Smoke test independente de abertura e exportação (`convert` / `render`):**
   - Executar `wordcraft-cli convert <saida.docx> <preview.pdf>` em modo **não-estrito por padrão** (para não gerar falsos positivos em extensões OOXML válidas no Word ainda parciais no WordCraft pré-`1.0`, como `asvg:svgBlip`, `m:groupChr`/`m:strikeBLTR` ou switches de `SEQ`/`REF`).
   - Habilitar `--strict` apenas via flag explícita ou em allowlist de fixtures sabidamente cobertos pela versão pinada do `wordcraft-cli`.
2. **Auditoria estrutural independente (`inspect`):**
   - Comparar o JSON estrutural retornado por `wordcraft-cli inspect <saida.docx>` contra a IR Canônica (headings, tabelas, figuras e *recall* de texto normalizado) para detectar perdas silenciosas de conteúdo.
3. **Taxonomia explícita de resultados de auditoria:**
   - Classificar saídas em `pass`, `docx-defect` (defeito real no `.docx` emitido), `tool-unsupported` (lacuna conhecida do `wordcraft-cli` pré-`1.0`) e `tool-unavailable` (binário ausente, timeout ou versão fora da faixa pinada).

### Frente B — Padrões de Engenharia Inspirados no WordCraft (Implementação *Clean-Room* em Rust no DocTeX)
Implementação integralmente *clean-room* no workspace `core/` (sem cópia de código do WordCraft; caso qualquer trecho MIT/Apache-2.0 venha a ser reutilizado no futuro, deverá constar em `THIRD_PARTY_NOTICES.md`):
1. **Validador XML/OPC nativo em Rust puro (Tier 0 — substitui `xmllint`):**
   - Centralizar em módulo/crate interno leve usando parser XML puro em Rust (`roxmltree` ou `quick-xml`, maduros no `crates.io`, zero C/FFI) reutilizado por `tex2docx-math-omml`, `tex2docx-ooxml-emitter`, `core/cli/tests/end_to_end_cli.rs` e pelo futuro subcomando `tex2docx validate`.
   - Validação **orientada a grafo de relacionamentos** (partindo de `_rels/.rels` -> `word/document.xml` -> `word/_rels/document.xml.rels`, sem assumir número fixo de partes): bem-formação XML e namespaces (`w:`, `m:`, `r:`, `asvg:`, `.svg`), integridade de todos os `rId` e alvos internos no ZIP, cobertura completa de `[Content_Types].xml`, pareamento de `w:bookmarkStart`/`w:bookmarkEnd`, unicidade de `wp:docPr/@id`, existência de estilos referenciados em `word/styles.xml` e ausência de `headerReference`/`footerReference` órfãos em `sectPr`.
   - **Impacto multiplataforma:** remove a dependência de `xmllint` nos testes e libera a execução de **`tex2docx-math-omml` e `tex2docx-ooxml-emitter` no Windows CI** (`.github/workflows/ci.yml`).
2. **Hardening de `ResolvedTemplate::from_docx_file` (`--template`, sequenciado após merge do PR #5):**
   - Evoluir o carregador de templates `.docx` externos para higienizar ou importar com segurança `word/theme/theme1.xml`, `word/numbering.xml` (incluindo listas multinível `ilvl > 0`), `docProps/core.xml`/`app.xml` e referências de cabeçalho/rodapé sem gerar `rId` órfãos.
   - Aplicar proteções defensivas na leitura de `.docx` arbitrários: bloqueio de *ZIP slip* (`..` e caminhos absolutos), limites de descompressão contra *ZIP bomb* e rejeição estrita de `<!DOCTYPE>`/`<!ENTITY>` (XXE/DTD).
3. **Retrocompatibilidade de `--report` + saída estruturada (`--report-schema v2`, `--json`, `tex2docx validate`):**
   - **Preservar `--report <path>` intacto** como array JSON de diagnósticos (contrato v1 validado em `end_to_end_cli.rs`).
   - Introduzir envelope estruturado (versão, métricas de blocos/equações/rótulos, tempos por estágio, resultado de validação OPC) via flag canônica única `--report-schema v2` (opt-in) e adicionar `--json` no stdout de `doctor`, `compile` e `validate`.
4. **Substituição métrica de fontes multiplataforma (fase inicial leve):**
   - Adotar tabela estática determinística de equivalência métrica (ex.: famílias TeX -> `CMU Serif`/`Latin Modern` -> `Liberation Serif`/`Carlito`) no emissor/template consumindo `layout.font_family` já existente na IR v1, sem adicionar `skrifa` na primeira entrega.

### Limites Explícitos (O que NÃO Incorporar)
1. **Não** adicionar dependências Git de `storytold/wordcraft` ou `storytold/craft-libs` em `core/Cargo.toml`.
2. **Não** substituir `core/ooxml-emitter` por `wordcraft-docx` nem `core/math-omml` pelo parser OMML do WordCraft.
3. **Não** reutilizar nomes, wordmarks, logos ou arquivos de `docs/brand/` do WordCraft (excluídos de MIT/Apache-2.0 por `LICENSE-brand.txt`).

### Fora de Escopo desta ADR (Trabalho Futuro em ADRs Próprios)
- **Pré-visualização local na GUI `desktop/` (Tauri v2):** será especificada em ADR próprio quando a implementação de `desktop/` iniciar (podendo avaliar `wordcraft-cli render` ou `docx-preview`).
- **Camada MCP / automação de agentes (`wordcraft-mcp`):** será desenhada em ADR futuro sobre o contrato JSON estável (`--report-schema v2` / `--json`), incluindo sandbox de diretórios com canonicalização anti-*symlink escape*, modo read-only padrão e `--automation-write-root` explícito.

---

## 3. Arquitetura de Validação em 3 Camadas (Tiers) e Matriz de Parâmetros (V2)

Para eliminar falsos positivos e manter a CI rápida e determinística nos 3 sistemas operacionais, a validação é dividida em **3 Tiers**:
- **Tier 0 (Obrigatório — 100% Rust nativo, Linux/macOS/Windows, `hard-fail`):** integridade ZIP/XML/OPC orientada a grafo + auditoria determinística `.aux` vs. `word/document.xml`.
- **Tier 1 (Opcional / CI Linux — via `wordcraft-cli` pinado):** `inspect` estrutural + `convert` em modo não-estrito (e `--strict` apenas em allowlist de fixtures).
- **Tier 2 (Nightly / PRs de layout — regressão visual em Linux com fontes pinadas):** `render` PNG + diff **intra-motor** contra *goldens* do próprio `.docx` + telemetria cross-engine contra `main.pdf` (complementado por verificação em Microsoft Word real para `F9`, OMML avançado e `asvg:svgBlip`).

### Matriz de Parâmetros Calibrada (V2)

| Categoria | Parâmetro | Valor Calibrado (V2) | Política / Critério |
| --- | --- | --- | --- |
| **Arquitetura QA** | `validation_tier` | `Tier 0` (3 SOs, `hard-fail`), `Tier 1` (Linux, `soft-fail` inicial), `Tier 2` (nightly/layout) | Isola validação determinística de ferramentas pré-`1.0` e libera Windows CI |
| **Descoberta CLI** | `wordcraft_bin_resolution` | `--wordcraft-bin` > `WORDCRAFT_CLI_BIN` > `PATH` (com `.exe` no Windows) | Ausente = `tool-unavailable` (`skip` informativo; erro apenas com `--require-wordcraft`) |
| **Reprodutibilidade** | `wordcraft_version_pin` | Tag/versão semver fixa + `sha256` em CI (binário pré-compilado de release; nunca compilar o workspace WordCraft a cada PR) + checagem via `wordcraft-cli --version` | Mismatch gera `warn` local e `tool-unavailable` em CI pinado |
| **Timeout** | `wordcraft_timeout_secs` | `inspect=15s`; `convert=30s + 1s/pág` (fallback `60s` sem contagem prévia); `render=45s + 2s/pág` (fallback `90s`, teto `180s`) | Escalado por operação/tamanho; `kill` garantido em timeout |
| **Modo Estrito** | `wordcraft_strict_mode` | `false` por padrão (placeholders viram `warn`); `true` apenas por flag ou allowlist de fixtures | Evita falsos positivos por lacunas pré-`1.0` do WordCraft em `svgBlip`/OMML/`SEQ` |
| **Validação OPC (Tier 0)** | `opc_invariants_max_errors` | `0` (`hard-fail`) para: XML/namespaces, `rId` quebrado, alvo ausente no ZIP, `[Content_Types]`, bookmarks não pareados, `wp:docPr/@id` duplicado, estilo ausente em `styles.xml`, `header/footerReference` órfão + suíte de testes negativos sintéticos | Substitui `xmllint` em `math-omml`, `ooxml-emitter` e `end_to_end_cli.rs` |
| **Auditoria `.aux` (Tier 0)** | `aux_label_match_rate` | `100%` (`hard-fail`) para rótulos suportados pela IR (`Section`, `Equation`, `Figure`, `Table`, `Theorem`); `unmapped_labels` separado como `warn` | Auditado diretamente sobre `word/document.xml`; elimina falsos negativos em docs longos |
| **Inspeção (Tier 1)** | `inspect_structural_delta_max` | `headings=0`, `tables=0`, `figures=0`, `text_token_recall >= 99.5%`, `paragraphs` informativo | Torna `wordcraft-cli inspect` mensurável sem sensibilidade a quebras de parágrafo |
| **Retrocompatibilidade** | `report_schema_version` | `--report` mantém array v1; `--report-schema v2` (envelope) e `--json` são opt-in | Preserva 100% dos testes existentes em `end_to_end_cli.rs` |
| **Regressão Visual (Tier 2)** | `render_dpi` | `150 DPI` (PNG sRGB 8-bit, normalizado ao tamanho físico da página em pt) | Resolução estável e reproduzível para diff |
| **Regressão Visual (Tier 2)** | `page_count_delta_max` | `0` em `01..03` sem `--template` (fontes pinadas); `max(1, ceil(0.05 * ref_pages))` em docs gerais; `N/A` quando `--template` altera geometria/colunas (`04`) | Evita falsos positivos em documentos longos e templates ABNT/IEEE |
| **Regressão Visual (Tier 2)** | `visual_diff_threshold` (DSSIM) | **Intra-motor** (DOCX vs golden DOCX): `<= 0.02` (`hard-fail` em Tier 2, com rotina controlada de re-baseline em bumps intencionais de layout/`wordcraft-cli`); **Cross-engine** (`LuaLaTeX` PDF vs DOCX): telemetria (`warn > 0.15`, nunca `hard-fail`) | Reconhece diferença fundamental entre Knuth-Plass (TeX) e layout *greedy* |
| **CI Determinístico** | `ci_font_policy` | Pacote de fontes pinado em Linux CI (`Latin Modern`/`CMU` + `Liberation`/`Carlito`) verificado no `doctor --json` | Evita deriva de métricas entre runners; diffs de pixel restritos ao Linux CI |
| **Promoção em CI** | `ci_promotion_criteria` | `soft-fail` -> `hard-fail` no Tier 1 Linux exige: versão pinada + `>= 20` execuções verdes consecutivas na `main` + `0%` falsos positivos em `01..04` | Porta objetiva e auditável para endurecimento |
| **Segurança (Subprocesso)** | `subprocess_hardening` | `shell=false` (`Command::new`), diretório temporário isolado, `kill` em timeout, cap de stdout/stderr `16 MiB` | Alinhado ao modelo de isolamento já usado no `tex-runner` |
| **Segurança (Templates)** | `template_zip_limits` | Max descomprimido `64 MiB` total / `16 MiB` por entrada; `xml_reject_dtd=true`; rejeitar `..` e caminhos absolutos | Mitiga *ZIP bomb*, *ZIP slip* e XXE/DTD em `--template` |

---

## 4. Registro do Ciclo de Auto-Melhoria Multiagente

A definição desta proposta e da Matriz de Parâmetros passou por um processo iterativo com 4 papéis distintos:
1. **Pesquisador WordCraft:** levantou arquitetura em camadas, `craft-libs` via Git, `wordcraft-cli`, capacidades OOXML/OMML/PDF/WASM, licença MIT/Apache-2.0 e `LICENSE-brand.txt`.
2. **Arquiteto DocTeX:** auditou `ooxml-emitter`, `ResolvedTemplate`, testes atuais (`docx_validation.rs`, `end_to_end_cli.rs`), bloqueio do `xmllint` no Windows CI e restrições da IR v1.
3. **Avaliador Crítico de Engenharia (Rodada 1 — média `6,0/10`):** apontou quebra retroativa em `--report`, ausência de pinagem SHA-256 do `wordcraft-cli`, necessidade de cobrir `math-omml` e `end_to_end_cli.rs` na remoção do `xmllint`, sequenciamento após o PR #5, hardening de segurança (ZIP slip/bomb, DTD, subprocessos) e recorte da Frente C para ADRs futuros.
4. **Otimizador de Parâmetros & QA (Rodada 1 — nota `5,5/10`):** demonstrou falsos positivos em `DSSIM <= 0.05` cross-engine, `wordcraft_strict_mode = true` por padrão e `page_count_delta_max = 0` em `04-advanced-templates`, propondo a arquitetura `Tier 0/1/2`, timeouts escalados, `aux_label_match_rate = 100%` para tipos suportados, `inspect_structural_delta_max`, `ci_font_policy` e critérios objetivos de promoção (`>= 20` runs verdes).

Todos os apontamentos da Rodada 1 foram incorporados na **V2**, reavaliada na **Rodada 2**:
- **Avaliador Crítico de Engenharia (Rodada 2):** média evoluiu de **`6,0/10` → `9,0/10`** (9/10 nos 5 critérios — **Aprovado**).
- **Otimizador de Parâmetros & QA (Rodada 2):** testabilidade evoluiu de **`5,5/10` → `9,2/10`** (**Aprovado**).
- Os ajustes finos da Rodada 2 (flag canônica única `--report-schema v2`, fallback de timeout sem contagem prévia de páginas, binário pré-compilado em CI, testes negativos sintéticos no Tier 0 e rotina de re-baseline no Tier 2) foram incorporados diretamente na versão final acima.
