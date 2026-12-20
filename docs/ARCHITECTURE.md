# Arquitetura do Compilador DocTeX (`LaTeX → DOCX`)

Este documento descreve em detalhes a arquitetura técnica do **DocTeX**, um compilador open-source, gratuito e multiplataforma (**macOS, Windows e Linux**) desenvolvido em **Rust**, cujo executável atual é `tex2docx`. Seu objetivo é converter documentos LaTeX (`.tex`) em arquivos Microsoft Word (`.docx`) nativos e totalmente editáveis, com máxima fidelidade visual e estrutural ao PDF produzido pelo próprio compilador TeX.

> **Escopo deste documento:** separa explicitamente o que está **implementado e validado na `main`** (7 crates Rust, 98 testes automatizados, CI nos 3 sistemas operacionais e arquitetura modular da [ADR 0003](adr/0003-modular-elements-architecture.md)) do que está **planejado** para as próximas ondas e fases.

---

## 1. Princípios Arquiteturais e Filosofia de Fidelidade 1:1

A engenharia do DocTeX se apoia em seis decisões fundamentais que diferenciam o projeto de conversores genéricos (como `pandoc` puro ou conversores puramente simbólicos):

1. **`LuaLaTeX` como oráculo de *ground truth*:** o DocTeX não reimplementa o motor tipográfico do TeX em memória. Ele executa o `LuaLaTeX` real (em diretório temporário isolado e sem escape de shell) para obter a verdade exata de geometria de página, margens, fonte, rótulos localizados, numeração de contadores (`.aux`) e bibliografia resolvida (`.bbl`).
2. **Representação Intermediária Canônica versionada (`IR v1`):** o contrato [`schemas/ir-v1.schema.json`](../schemas/ir-v1.schema.json) desacopla completamente o *frontend* (leitura do `.tex`) do *backend* (emissão OOXML). Isso permite plugar novos frontends (como `LaTeXML` / `latexml-oxide` ou `LuaLaTeX + luamml`) sem reescrever o emissor Word.
3. **Modularização por elementos textuais dentro dos 7 crates (ADR 0003):** em vez de concentrar milhares de linhas em um arquivo monolítico ou explodir o repositório em dezenas de crates, o núcleo transversal (`C1–C4`) e as famílias de elementos textuais (`M01–M29`) vivem como submódulos coesos e espelhados em `frontend-tex/src/elements/` e `ooxml-emitter/src/elements/`.
4. **Fidelidade visual 1:1 sem distorções artificiais:** no modo padrão (sem `--profile` nem `--template`), o `.docx` replica geometria de página, margens, recuo de parágrafo (`\parindent`), entrelinha (`\baselineskip`), tipografia (`CMU Serif` / `Latin Modern`) e títulos do LaTeX.
   - Fontes são mantidas em **escala horizontal 100%** (nunca espremidas artificialmente para compensar pequenas diferenças métricas).
   - **Sem hifenização automática forçada:** o emissor não grava `<w:autoHyphenation/>` em `word/settings.xml`, respeitando a convenção editorial do Microsoft Word.
   - **Abertura limpa no Microsoft Word:** o emissor não grava `<w:updateFields w:val="true"/>` nem `w:dirty="true"` nos campos; em vez disso, pré-calcula os valores em cache (`SEQ`, `REF`, `TOC`, `LOF`, `LOT`) a partir do `.aux`, evitando o alerta de segurança de "referências externas" ao abrir o documento. Ainda assim, todos os campos permanecem 100% dinâmicos ao atualizar via `F9`.
5. **Saída nativa e editável:** matemática é emitida como **OMML nativo** (`m:oMath` / `m:oMathPara`), referências cruzadas como campos **`SEQ` + `Bookmark` + `REF`**, sumários como campos **`TOC`** e diagramas programáticos como **`asvg:svgBlip` vetorial + fallback PNG 2×**.
6. **Mesmo núcleo na CLI e no Desktop:** toda a lógica de compilação reside em `core/`. A interface CLI (`core/cli`) e o aplicativo gráfico multiplataforma (`desktop/`, Tauri v2 — [ADR 0004](adr/0004-desktop-architecture-and-preview.md)) consomem diretamente a mesma biblioteca Rust.

---

## 2. Visão Geral do Pipeline Ponta a Ponta

O fluxo de compilação de um documento `.tex` para `.docx` atravessa **sete estágios determinísticos** com agregação ordenada de diagnósticos (`Diagnostic`):

```mermaid
flowchart TD
    IN["Projeto LaTeX (.tex, .bib, imagens)"] --> S1["1. Motor TeX Isolado (core/tex-runner)"]
    IN --> S2["2. Pré-processamento e Macros (core/frontend-tex)"]

    S1 -->|"layout_probe + .aux + .bbl + .log"| S4
    S2 -->|".tex expandido (inclusões, macros, diretivas)"| S3["3. Externalização Gráfica Paralela (core/graphics)"]

    S3 -->|"SVG (--no-fonts) + PNG 2x + .tex reescrito"| S4["4. Frontend Plugável TexFrontend (PandocFrontend)"]
    S4 -->|"Reconciliação de floats via .aux + validação"| IR["5. IR Canônica v1 (core/ir)"]

    IR --> MATH["6a. Tradutor Matemático (core/math-omml)"]
    IR --> EMIT["6b. Emissor Unificado OOXML (core/ooxml-emitter)"]
    TPL["Modo Fiel 1:1 / Perfil / --template .docx"] --> EMIT
    MATH -->|"OMML (m:oMath / m:oMathPara)"| EMIT

    EMIT --> OUT["7. Pacote OPC/ZIP (.docx nativo)"]
    EMIT --> REP["Relatório de Diagnósticos (JSON / CLI)"]
```

### Sequência exata de execução (`compile_tex_to_ir_with_frontend` → `emit_docx_to_file_with_config`)

1. **Verificação de disponibilidade do frontend** (`TexFrontend::check_available`): garante que o parser configurado (atualmente `pandoc`) está disponível antes de iniciar trabalho pesado.
2. **Passagem de *ground truth* no TeX** (`run_tex_ground_truth`, opcionalmente desabilitada com `--no-tex`):
   - Copia o projeto para um diretório temporário isolado (nunca polui o diretório-fonte com `.aux`/`.log`/`.bbl`).
   - Injeta uma sonda leve (`layout_probe.rs`) para registrar medidas reais do TeX (`\paperwidth`, `\paperheight`, `\textwidth`, `\textheight`, `\oddsidemargin`, `\topmargin`, `\parindent`, fonte base, idioma, colunas e nomes localizados como `\chaptername`, `\contentsname`, `\figurename`, `\tablename`, `\refname`).
   - Executa `LuaLaTeX` (com `--no-shell-escape`, `openout_any=p`, `-interaction=nonstopmode` e *timeout*) em múltiplas passagens, executando `bibtex` automaticamente quando há citações/bibliografia.
   - Extrai mapa determinístico de rótulos (`.aux`), entradas bibliográficas formatadas (`.bbl`), metadados reais de layout e diagnósticos do `.log`.
3. **Pré-processamento estrutural** (`preprocess_tex_with_options`):
   - Resolve recursivamente `\input` e `\include` com guarda explícita contra ciclos infinitos.
   - Expande macros definidas pelo autor (`\newcommand`, `\renewcommand`, `\providecommand`, `\DeclareMathOperator`, com proteção contra recursão cíclica `FE012`).
   - Extrai configurações de `fancyhdr`/`\pagestyle` e reescreve diretivas de relatório (`\tableofcontents`, `\listoffigures`, `\listoftables`, `\newpage`/`\clearpage`) em marcadores estáveis.
   - Extrai a paleta de cores `xcolor` (`\definecolor`, `\colorlet`, misturas `cor!pct`) e reescreve ambientes `longtable`, `tabularx`, `\rowcolor` e `\cellcolor` em marcadores preservados pelo parser.
4. **Externalização vetorial paralela** (`externalize_programmatic_graphics`):
   - Localiza blocos programáticos (`tikzpicture`, `pgfplots`, `tikz-cd`), monta microdocumentos `standalone` herdando bibliotecas e definições gráficas do preâmbulo, compila em paralelo com `LuaLaTeX` → `dvisvgm --no-fonts` (SVG puro com fontes em *paths*) e rasteriza PNG 2× em Rust via `resvg`.
   - Substitui cada bloco no `.tex` intermediário por `\includegraphics` apontando para o asset compilado.
5. **Conversão para IR Canônica e reconciliação** (`TexFrontend::parse_to_ir`):
   - Converte o AST do frontend (`PandocFrontend`) em `tex2docx_ir::Document` delegando cada família textual aos submódulos em `core/frontend-tex/src/elements/`.
   - Enriquece o documento com rótulos `.aux`, citações `\bibcite`, bibliografia `.bbl`, layout extraído e `HeaderFooterConfig`.
   - Executa `reconcile_floats_with_aux_pages`, reposicionando figuras/tabelas flutuantes quando o LaTeX as moveu para uma página posterior, aproximando a paginação real do PDF.
   - Agrega todos os diagnósticos na ordem determinística `TeX Runner → Pré-processador → Gráficos → Frontend` e valida todas as invariantes estruturais da IR (`validate_document`).
6. **Emissão OOXML e tradução OMML** (`emit_docx_bytes_with_config`):
   - Resolve o estilo/geometria (`ResolvedTemplate`): modo fiel 1:1 ao TeX (padrão), perfil embutido (`default`, `abnt`, `ieee`, `corporate`) ou arquivo externo `--template`.
   - Orquestra `word/document.xml` em `document_xml.rs` delegando a serialização aos 8 submódulos em `core/ooxml-emitter/src/elements/` e traduzindo fórmulas inline/display via `core/math-omml`.
   - Emite partes complementares ECMA-376 (`styles.xml`, `numbering.xml`, `settings.xml`, `footnotes.xml`, `header1.xml`, `header_empty.xml`, `footer1.xml`, `footer_plain.xml`, `footer_empty.xml`, `fontTable.xml`, `[Content_Types].xml`, `_rels/.rels`, `word/_rels/document.xml.rels` e mídia em `word/media/`).
7. **Empacotamento OPC/ZIP (`zip` 9.9.0):** grava o arquivo `.docx` final pronto para abertura limpa no Microsoft Word, LibreOffice ou Google Docs e, se solicitado (`--report`), exporta o relatório de diagnósticos em JSON.

---

## 3. Topologia do Workspace Rust (`core/` — 7 Crates)

O workspace Rust (`edition = "2024"`, `resolver = "2"`) mantém fronteiras estritas de responsabilidade entre **7 crates**:

```mermaid
flowchart LR
    CLI["tex2docx-cli"] --> FE["tex2docx-frontend-tex"]
    CLI --> EMIT["tex2docx-ooxml-emitter"]
    CLI --> RUN["tex2docx-tex-runner"]
    CLI --> IR["tex2docx-ir"]

    FE --> IR
    FE --> RUN
    FE --> GFX["tex2docx-graphics"]

    GFX --> RUN
    GFX --> IR

    RUN --> IR

    EMIT --> IR
    EMIT --> MATH["tex2docx-math-omml"]

    MATH --> IR
```

| Crate | Pasta | Responsabilidade central | Módulos principais | Testes dedicados |
| --- | --- | --- | --- | --- |
| `tex2docx-ir` | [`core/ir/`](../core/ir/) | Modelo de dados da IR v1, geração determinística de bookmarks e validador de invariantes | `model.rs`, `bookmark.rs`, `validate.rs` | `schema_and_invariants.rs` (6 testes) |
| `tex2docx-tex-runner` | [`core/tex-runner/`](../core/tex-runner/) | Descoberta de binários TeX, execução isolada de `LuaLaTeX`/`BibTeX`, sonda de layout e parsers `.aux`/`.bbl`/`.log` | `discovery.rs`, `runner.rs`, `layout_probe.rs`, `aux_parser.rs`, `bbl_parser.rs`, `log_parser.rs` | `runner_and_parsers.rs` (10), unitários (6) e `package_recovery.rs` (1) |
| `tex2docx-graphics` | [`core/graphics/`](../core/graphics/) | Extração de blocos TikZ/PGFPlots/tikz-cd, compilação paralela `standalone` + `dvisvgm`, rasterização PNG 2× (`resvg`) e leitura de dimensões | `extractor.rs`, `compiler.rs`, `rasterizer.rs` | `graphics_pipeline.rs` (2 testes) |
| `tex2docx-frontend-tex` | [`core/frontend-tex/`](../core/frontend-tex/) | Pré-processamento, expansão de macros, diretivas de relatório/cores/tabelas, trait `TexFrontend`, adapter `PandocFrontend` e pipeline até IR | `pipeline.rs`, `preprocess.rs`, `macros.rs`, `report_directives.rs`, `colors_and_tables.rs`, `frontend.rs`, `pandoc.rs`, `elements/*` | unitários (11) + `frontend_pipeline.rs` (6) |
| `tex2docx-math-omml` | [`core/math-omml/`](../core/math-omml/) | Compilador nativo LaTeX Math → OMML (lexer, parser recursivo, AST, tabela de símbolos Unicode numéricos, serializador XML) | `lexer.rs`, `parser.rs`, `ast.rs`, `symbols.rs`, `omml.rs` | `omml_translation.rs` (7 testes) |
| `tex2docx-ooxml-emitter` | [`core/ooxml-emitter/`](../core/ooxml-emitter/) | Perfis editoriais/templates, partes ECMA-376, orquestrador `document_xml.rs`, submódulos de elementos e empacotador OPC/ZIP | `emitter.rs`, `template.rs`, `parts.rs`, `document_xml.rs`, `elements/*` | `docx_validation.rs` (2) + `nesting_contracts.rs` (5) + `template_tests` (5) + `opc_validator.rs` (10) |
| `tex2docx-cli` | [`core/cli/`](../core/cli/) | Interface de linha de comando (`tex2docx`), geração de templates de referência e instalação/normalização de fontes (`font_fix.rs`) | `main.rs`, `report.rs`, `font_fix.rs` | unitários (7) + `end_to_end_cli.rs` (11) + `json_cli.rs` (5) |

**Total atual na `main`:** **98 testes automatizados** (unitários, de contrato, de segurança, de validação XML e de ponta a ponta).

---

## 4. Arquitetura Modular por Elementos Textuais (`C1–C4` + `M01–M29`)

Formalizada na [ADR 0003](adr/0003-modular-elements-architecture.md) e acompanhada na matriz viva [`docs/ELEMENTS_MATRIX.md`](ELEMENTS_MATRIX.md), a organização interna do compilador combina **4 módulos de núcleo transversal (`C1–C4`)** com **29 famílias de elementos textuais (`M01–M29`)**.

### 4.1 Núcleo transversal (`C1–C4`)

| Núcleo | Papel arquitetural | Localização no código |
| --- | --- | --- |
| **C1** | Pré-processamento, inclusões (`\input`/`\include`), expansão de macros e normalização pré-frontend | `core/frontend-tex/src/{preprocess,macros,report_directives,colors_and_tables}.rs` |
| **C2** | Interface plugável de leitura TeX (`trait TexFrontend`) e parser matemático nativo | `core/frontend-tex/src/frontend.rs`, `core/math-omml/` |
| **C3** | *Ground truth* multi-passagem via `LuaLaTeX` + `BibTeX` (`.aux`, `.bbl`, `.log`, `layout_probe`) | `core/tex-runner/src/{runner,aux_parser,bbl_parser,log_parser,layout_probe}.rs` |
| **C4** | Empacotador OPC/ZIP, estilos/templates, partes auxiliares e estado de emissão (`EmitState`) | `core/ooxml-emitter/src/{emitter,parts,template,document_xml}.rs` |

### 4.2 Espelhamento de submódulos textuais (`elements/`)

Os arquivos centrais (`pandoc.rs` e `document_xml.rs`) atuam como **orquestradores finos** (reduzidos em mais de 55% na Onda 0), delegando cada família textual a submódulos dedicados:

| Família textual | Frontend (`core/frontend-tex/src/elements/`) | Emissor OOXML (`core/ooxml-emitter/src/elements/`) | Outros crates envolvidos |
| --- | --- | --- | --- |
| **M01 / M20 / M21** (Parágrafos, títulos, inline, `SEQ`/`REF`, links) | `pandoc.rs` + `elements/citations.rs` | `document_xml.rs` + `elements/fields.rs` | `core/ir` (`bookmark.rs`) |
| **M02a / M02b** (`TOC`, `LOF`, `LOT`) | `report_directives.rs` | `elements/toc.rs` | `core/tex-runner` (`.aux` páginas) |
| **M03 / M09** (Seções, `fancyhdr`, `titlePg`, float page) | `report_directives.rs` | `elements/sections.rs` + `parts.rs` | `core/tex-runner` (`layout_probe.rs`) |
| **M04a / M04b / M06** (Figuras, imagens, TikZ/PGFPlots) | `elements/figures.rs` | `elements/figures.rs` | `core/graphics/` |
| **M05a / M05b** (Tabelas, `booktabs`, `longtable`, `tabularx`, `colortbl`) | `colors_and_tables.rs` + `elements/tables.rs` | `elements/tables.rs` | `core/tex-runner` (`.aux`) |
| **M07 / M22** (Metadados, título, resumo, citações e bibliografia) | `elements/metadata.rs` + `elements/citations.rs` | `elements/metadata.rs` | `core/tex-runner` (`bbl_parser.rs`) |
| **M14** (Teoremas, lemas, definições, provas `amsthm`) | `elements/theorems.rs` | `elements/theorems.rs` | `core/tex-runner` (`.aux`) |
| **M17** (Matemática inline, equações numeradas e `align`) | `elements/math.rs` | `elements/math.rs` | `core/math-omml/` |

### 4.3 Contratos críticos de aninhamento

Toda evolução de elemento textual deve preservar os **7 contratos de composição** entre módulos (validados em [`core/ooxml-emitter/tests/nesting_contracts.rs`](../core/ooxml-emitter/tests/nesting_contracts.rs)):

1. **Nota de rodapé (`M19`) em tabela (`M05a`) ou legenda:** âncora registrada inline com corpo diferido válido em `word/footnotes.xml`.
2. **Listas (`M11`) e múltiplos blocos dentro de nota de rodapé (`M19`):** `Inline::Footnote` aceita `Vec<Block>` arbitrário.
3. **Matemática (`M17`) dentro de células de tabela (`M05a`):** escopo isolado por célula preservando `<m:oMath>` e `<w:p>` final obrigatório em `<w:tc>`.
4. **Matemática (`M17`) em títulos (`M01b`) e Sumário (`M02a`):** OMML nativo no corpo do título e texto plano seguro na prévia em cache do `TOC` (`flatten_inlines_plain`).
5. **Campos compostos em classes com capítulos (`report`/`book`):** `SEQ <tipo> \* ARABIC \s 1` com prefixo `C.` dentro do mesmo bookmark para sobreviver a `F9`.
6. **Isolamento de `TOCHeading`:** títulos de `Contents`, `List of Figures` e `List of Tables` usam estilo sem `outlineLvl` para nunca poluir o próprio Sumário nem o campo `STYLEREF 1` do cabeçalho.
7. **Sem alerta de segurança ao abrir no Word:** nenhum `<w:updateFields w:val="true"/>` nem `w:dirty="true"`.

---

## 5. Contrato da Representação Intermediária Canônica (`IR v1`)

Definida em [`schemas/ir-v1.schema.json`](../schemas/ir-v1.schema.json) e espelhada em [`core/ir/src/model.rs`](../core/ir/src/model.rs) (com `#[serde(deny_unknown_fields)]`), a **IR v1** (`schema_version = "1.0"`) é a fronteira imutável entre parsing e emissão.

```mermaid
classDiagram
    class Document {
        +String schema_version
        +Metadata metadata
        +Vec~Block~ blocks
        +BTreeMap~String, LabelEntry~ labels
        +Vec~BibliographyEntry~ bibliography
        +Vec~Diagnostic~ diagnostics
    }
    class Metadata {
        +Vec~Inline~ title
        +Vec~Inline~ subtitle
        +Vec~Author~ authors
        +Option~String~ date
        +Option~String~ language
        +Vec~Block~ abstract_blocks
        +Option~String~ document_class
        +Option~LayoutMetadata~ layout
    }
    class LayoutMetadata {
        +Option~f64~ paper_width_pt
        +Option~f64~ paper_height_pt
        +Option~f64~ text_width_pt
        +Option~f64~ margin_left_pt
        +Option~f64~ parindent_pt
        +Option~f64~ font_size_pt
        +bool two_column
        +Option~HeaderFooterConfig~ header_footer
    }
    class LabelEntry {
        +String bookmark_id
        +LabelKind kind
        +Option~String~ counter_name
        +String resolved_number
        +Option~u32~ resolved_page
    }
    Document *-- Metadata
    Metadata *-- LayoutMetadata
    Document *-- LabelEntry
```

### Variantes suportadas na IR v1

- **10 variantes de `Block`:**
  1. `Heading` (`level: 1..=6`, `numbered`, `label`, `content`)
  2. `Paragraph` (`style`, `content`)
  3. `MathBlock` (`environment`, `latex`, `mathml`, `numbered`, `label`, `resolved_number`)
  4. `List` (`ordered`, `items: Vec<Vec<Block>>`)
  5. `Table` (`label`, `caption`, `booktabs`, `long_table`, `full_width`, `rows: Vec<TableRow>` com `shading_hex`, `colspan`, `rowspan`, `align`)
  6. `Figure` (`label`, `caption`, `width_fraction`, `assets: FigureAssets` com `svg_path`, `fallback_png_path`, `width_pt`, `height_pt`)
  7. `Theorem` (`kind`, `title`, `numbered`, `label`, `body`)
  8. `CodeBlock` (`language`, `code`, `caption`, `label`)
  9. `PageBreak`
  10. `GeneratedList` (`TableOfContents`, `ListOfFigures`, `ListOfTables`)
- **6 variantes de `Inline`:** `Text` (`marks: Bold|Italic|Underline|Code|Superscript|Subscript|Smallcaps`, `color`), `MathInline`, `CrossRef` (`Ref|Eqref|Autoref|Cref|Pageref`), `Citation`, `Link`, `Footnote` (`blocks: Vec<Block>`).
- **Política de evolução (`hotspot:ir-schema`):** mudanças em `schemas/ir-v1.schema.json` e `core/ir/src/model.rs` devem ser estritamente **aditivas e retrocompatíveis** (campos opcionais com `#[serde(default)]`), validadas pelos testes de schema JSON (`jsonschema`) antes de outras trilhas dependerem delas.

---

## 6. Detalhamento Interno dos Subsistemas

### 6.1 `core/tex-runner` — Execução Isolada e Extração de Verdade TeX
- **Descoberta multiplataforma (`discovery.rs`):** busca `lualatex`, `bibtex` e `dvisvgm` no `PATH` e em diretórios padrão de cada SO (MacTeX `/Library/TeX/texbin`, TeX Live, MiKTeX, TinyTeX).
- **Gerenciador de pacotes (`tinytex.rs`)** — a descoberta considera o caminho do LuaLaTeX e seu destino real. O gerenciador vem da mesma árvore. No Windows, o runner chama `tlmgr.exe` ou o script `tlmgr.pl` diretamente pelo Perl incluído na distribuição, sem invocar arquivos de lote. O [bootstrap pessoal](../scripts/README.md#tinytex-pessoal) é independente.
- **Recuperação de falhas** — `RunnerConfig.install_missing_packages` começa desativado. Com a opção ativa, o runner restringe nomes a até 96 caracteres ASCII alfanuméricos, hífen ou sublinhado, com início alfanumérico. Usa argumentos separados, repositório HTTPS fixo, até 120 segundos por comando e no máximo cinco instalações distintas por compilação. Arquivos repetidos e provedores ambíguos interrompem a recuperação. Cada tentativa recomeça com uma cópia limpa.
- **Sonda de layout (`layout_probe.rs`):** captura dimensões exatas em `pt` diretamente dos registradores do `LuaLaTeX` e os rótulos traduzidos pelo `babel`/classe (`Chapter`/`Capítulo`, `Contents`/`Sumário`, `Figure`/`Figura`, `Table`/`Tabela`, `References`/`Referências`), permitindo fidelidade 1:1 sem heurísticas frágeis.
- **Parsers especializados:**
  - `aux_parser.rs`: interpreta `\newlabel` (inclusive formato expandido de 5 campos do `hyperref`, chaves aninhadas e `cleveref`) e `\bibcite`, gerando `bookmark_id` determinístico (`make_bookmark_id`) compatível com as regras de nomes do Word (ASCII, ≤ 40 caracteres, único por hash estável).
  - `bbl_parser.rs`: extrai entradas `\bibitem` com ou sem rótulo opcional e preserva formatação inline básica da bibliografia compilada pelo BibTeX.
  - `log_parser.rs`: identifica pacotes ausentes (`File '...sty' not found`), erros fatais e avisos de referências indefinidas convertendo-os em `Diagnostic`.

### 6.2 `core/graphics` — Externalização Vetorial Paralela
- **Extração (`extractor.rs`):** detecta ambientes `tikzpicture`, `pgfplots` e `tikz-cd`, preservando bibliotecas (`\usetikzlibrary`, `\usepgfplotslibrary`), definições de cor e macros gráficas do preâmbulo original.
- **Compilação (`compiler.rs`):** gera microdocumentos `\documentclass[tikz,border=4pt]{standalone}` e compila múltiplos diagramas em paralelo (`LuaLaTeX` → `.dvi` → `dvisvgm --no-fonts` → `.svg`). O parâmetro `--no-fonts` converte glifos em curvas vetoriais (`<path>`), eliminando quebras de fonte dentro do Word.
- **Rasterização em Rust puro (`rasterizer.rs`):** usa `resvg` + `tiny-skia` para gerar o fallback **PNG 2×** a partir do SVG sem exigir `pdftoppm`/Poppler nem ImageMagick no sistema do usuário, além de inspecionar dimensões reais (`inspect_raster_dimensions_pt`) de imagens PNG/JPEG.

### 6.3 `core/frontend-tex` — Pré-processamento e Frontend Plugável
- **Inclusões seguras (`preprocess.rs`):** resolve `\input` e `\include` preservando caminhos relativos e bloqueando ciclos de inclusão.
- **Expansor de macros (`macros.rs`):** expande `\newcommand`, `\renewcommand`, `\providecommand` (0 a 9 argumentos + argumento opcional) e `\DeclareMathOperator`/`\DeclareMathOperator*`, respeitando comentários `%`, ambientes verbatim e fronteiras de comandos, com proteção contra loops recursivos (`FE012`).
- **Cores, tabelas e relatórios (`colors_and_tables.rs`, `report_directives.rs`):**
  - Resolve paleta `xcolor` (`HTML`, `RGB`, `rgb`, cores nomeadas, `\colorlet`, misturas `cor!pct!cor2`).
  - Reescreve `longtable` (deduplicando `\endfirsthead`/`\endhead`), `tabularx`/`tabular*` (sinalizando `full_width = true`), `\rowcolor` e `\cellcolor` em marcadores seguros.
  - Extrai slots e réguas de `fancyhdr` (`\lhead`, `\chead`, `\rhead`, `\lfoot`, `\cfoot`, `\rfoot`, `\headrulewidth`, `\footrulewidth`, `\leftmark`, `\rightmark`, `\thepage`, `\pageref{LastPage}`).
- **Abstração `trait TexFrontend` (`frontend.rs`):** define o contrato plugável (`name`, `check_available`, `parse_to_ir`). A implementação padrão é `PandocFrontend`, que invoca `pandoc -f latex -t json` e converte o JSON AST via `pandoc.rs` + `elements/`.

### 6.4 `core/math-omml` — Tradutor Nativo `LaTeX Math → OMML`
Pipeline interno de 4 fases puramente em Rust:
1. **Lexer (`lexer.rs`):** tokeniza comandos `\cmd`, chaves, operadores, índices `_`/`^`, delimitadores e texto literal.
2. **Parser (`parser.rs` → `ast.rs`):** constrói AST matemática cobrindo frações (`\frac`, `\dfrac`, `\tfrac`, `\over`), raízes (`\sqrt[n]{x}`), somatórios/integrais/produtórios (`m:nary`), delimitadores extensíveis (`\left`/`\right`, `\Bigl`/`\Bigr`), acentos (`\hat`, `\bar`, `\vec`, `\tilde`, `\dot`), estilos (`\mathbf`, `\mathbb`, `\mathcal`, `\mathrm`, `\text`), matrizes (`pmatrix`, `bmatrix`, `vmatrix`, `cases`, `aligned`, `array`), `\operatorname`/`\operatorname*`, `\underbrace`/`\overbrace`, `\overset`/`\underset`, `\cancel`, `\pmod` e binômios.
3. **Tabela de símbolos (`symbols.rs`):** converte comandos LaTeX para caracteres/entidades numéricas Unicode compatíveis com OMML (nunca entidades HTML nomeadas como `&alpha;`, que o Word rejeita).
4. **Serializador (`omml.rs`):** gera XML OMML válido (`<m:oMath>` inline e `<m:oMathPara><m:oMath>` display), aplicando a fonte matemática configurada (`Cambria Math` ou `Latin Modern Math` / `STIX Two Math`) e emitindo diagnósticos explícitos para comandos desconhecidos sem corromper o XML.

### 6.5 `core/ooxml-emitter` — Emissor Unificado `.docx` (ECMA-376)
- **Resolução de template (`template.rs`):**
  - **Modo padrão fiel 1:1 (`latex_faithful = true`):** lê `LayoutMetadata` do `LuaLaTeX` e gera `word/styles.xml` e `w:sectPr` com margens, tamanho de papel, `\parindent`, fonte (`CMU Serif` / `Latin Modern`), espaçamentos de `article.cls` / `report.cls` (`Chapter N` + título em `50 hp`, `Heading2` com tab stop de `780 twips`) e estilo isolado `TOCHeading`.
  - **Perfis editoriais (`--profile`):** `default`, `abnt`, `ieee` (com transição 1 coluna no título → 2 colunas contínuas no corpo) e `corporate` (`Calibri`, azul institucional `#1F4E79`).
  - **Template externo (`--template <arquivo.docx>`):** extrai `styles.xml`, `numbering.xml`, `sectPr` e cabeçalhos/rodapés de um `.docx` de referência.
- **Orquestrador + 8 emissores de elementos (`document_xml.rs` + `elements/`):**
  - `sections.rs`: constrói `w:sectPr` customizados para capa verticalmente centralizada (`titlepage`), páginas `plain` (1ª página de capítulo/Sumário sem cabeçalho `fancyhdr` via `<w:titlePg/>` + `header_empty.xml` + `footer_plain.xml`), reinício de paginação (`<w:pgNumType w:start="1"/>`) e páginas finais centralizadas exclusivas de floats.
  - `tables.rs`: mapeia grelhas 2D com `w:gridSpan` e `w:vMerge`, regras tipográficas `booktabs` (`\toprule`/`\midrule`/`\bottomrule`), repetição de cabeçalho (`<w:tblHeader/>`) e proteção contra quebra de linha (`<w:cantSplit/>`), alinhamento vertical ao topo (`<w:vAlign w:val="top"/>`), supressão de hifenização em células (`<w:suppressAutoHyphens/>`), espaçamento exato de legenda em `longtable` (parágrafo espaçador de `220 twips` com `<w:keepNext/>`), e algoritmo de largura proporcional ponderada (`compute_proportional_col_widths`) para `tabularx` garantindo que colunas curtas não quebrem indevidamente.
  - `math.rs`: emite equações numeradas em tabela sem bordas de 3 colunas (equação centralizada + número `(N)` ou `(C.N)` alinhado à direita) e sistemas `align` alinhados pelo operador `&` com larguras calculadas por estimativa visual.
  - `figures.rs`: emite DrawingML (`wp:inline`, `a:graphic`, `pic:pic`) com `asvg:svgBlip` referenciando o SVG vetorial e fallback PNG 2× no `a:blip` principal, respeitando proporção e largura máxima útil (`content_width_twips`).
  - `toc.rs`: emite campos nativos `TOC \o "1-3" \h \z \u` (Sumário), `TOC \h \z \c "Figure"` (LOF) e `TOC \h \z \c "Table"` (LOT), acompanhados de prévia multi-parágrafo já formatada com líderes pontilhados e números de página reais do `.aux`.
  - `fields.rs`: centraliza `SEQ` (com suporte automático a `\s 1` em números compostos `C.N` de `report`/`book`), `REF <bookmark> \h`, bookmarks, runs estilizados e cores RGB.
- **Empacotamento (`emitter.rs`, `parts.rs`):** escreve todas as partes OPC com `<w:lang w:val="..."/>` propagado a partir do idioma do documento e compacta via `zip 9.9.0`.

### 6.6 `core/cli` — Interface `tex2docx` e Utilitários de Fonte
Subcomandos ativos no binário `tex2docx`:
- `tex2docx compile <in.tex> -o <out.docx> [--template <ref.docx> | --profile default|abnt|ieee|corporate] [--report <diag.json>] [--report-schema v1|v2] [--no-tex | --install-missing-packages] [--json]`
- `tex2docx inspect <in.tex> [--no-tex]` — imprime a IR v1 em JSON formatado para depuração.
- `tex2docx validate <arquivo.docx> [--json]` — verifica o pacote com o validador Tier 0.
- `tex2docx doctor [--json]` — informa a distribuição ativa, os caminhos de `lualatex`, `dvisvgm`, `pandoc` e a disponibilidade do `tlmgr`.
- `tex2docx generate-templates [dir]` — regenera os 4 templates de referência em `templates/`.
- `tex2docx install-fonts` — localiza fontes `CMU Serif` / `Latin Modern` na instalação TeX local e instala no diretório de fontes do usuário com normalização de tabelas OpenType (`OS/2` / `name` / checksums) via `font_fix.rs`, corrigindo problemas conhecidos de peso sintético/itálico no Microsoft Word.

#### Contrato JSON da CLI

`--json` reserva stdout para um único objeto, inclusive em caso de falha. Os campos comuns são `command`, `ok` (booleano) e `error` (mensagem ou `null`). O processo retorna 0 quando a operação termina com sucesso, 1 em falhas operacionais e 2 em erros de uso. Falhas anteriores à geração de resultados podem trazer apenas os campos comuns.

- `doctor` devolve `tools` com as chaves `lualatex`, `dvisvgm`, `pandoc` e `tlmgr`. Apenas as três primeiras afetam o código de saída. O campo `distribution` informa `TinyTeX`, `TeX Live`, `MacTeX`, `MiKTeX`, `Desconhecida` ou `null` sem motor. Cada entrada contém `found` e `path`, com caminho nulo se a ferramenta estiver ausente.
- `validate` devolve `file` e `valid`. Arquivos ausentes, ZIP ilegível e violações do perfil Tier 0 retornam 1. A leitura usa `validator::validate_reader` diretamente no arquivo. A validação estrutural não avalia fidelidade visual.
- `compile --json` devolve o envelope v2 em stdout. A seleção de schema do arquivo é independente. `--report` mantém a serialização original do array em v1, inclusive com `--json`. A opção `--report-schema v2` grava o envelope no arquivo solicitado. A falha ao gravar v1 mantém o aviso legado e acrescenta `report_warning` quando há saída JSON. A falha ao gravar v2 retorna 1.

Quando há saída JSON ou relatório v2, a CLI valida os bytes emitidos com `validator::validate_docx`. Uma falha OPC retorna 1 e preserva o DOCX para inspeção. O fluxo padrão v1 dispensa essa etapa. O campo `ok` indica o resultado da operação. Consulte `diagnostics` para avaliar os avisos e erros registrados na IR e na emissão.

| Campo do envelope v2 | Significado |
| --- | --- |
| `schema_version` | String `"v2"` |
| `output`, `bytes` | Caminho e tamanho do DOCX |
| `metrics.blocks` | Blocos da IR, incluindo resumo, listas, células, teoremas e notas |
| `metrics.equations`, `metrics.figures`, `metrics.labels` | Blocos de matemática em destaque, blocos de figura e entradas do mapa de rótulos |
| `timings_ms.frontend` | Geração da IR, incluindo as ferramentas externas acionadas |
| `timings_ms.emission` | Emissão e gravação do DOCX |
| `timings_ms.validation` | Validação XML/OPC. Os três tempos são milissegundos inteiros e podem ser zero |
| `opc.valid`, `opc.error` | Resultado Tier 0 e primeira falha ou `null` |
| `diagnostics` | Mesmo array de diagnósticos da v1 |

---

## 7. Modelo de Segurança e Isolamento

O compilador trata documentos `.tex` de entrada como **código potencialmente não confiável**:

| Vetor de risco | Mitigação implementada | Verificação automatizada |
| --- | --- | --- |
| Execução arbitrária via `\write18` | `LuaLaTeX` sempre executado com `--no-shell-escape` | `security_blocks_write18_and_lua_os_execute` |
| Execução de sistema via `\directlua{os.execute(...)}` | Modo restrito do motor TeX + bloqueio de shell escape | `security_blocks_write18_and_lua_os_execute` |
| Escrita fora do diretório de build | Variável de ambiente `openout_any=p` + execução em diretório temporário exclusivo | `compiles_minimal_fixture_and_extracts_exact_aux_labels_without_polluting_source` |
| Loops infinitos no TeX (`\def\a{\a}\a`) | *Timeout* rígido configurável no processo filho com encerramento forçado | `security_enforces_timeout_on_infinite_tex_loop` |
| Ciclos de `\input` / `\include` | Rastreamento de pilha de arquivos canônicos visitados | `preprocessor_guards_against_include_cycles` |
| Recursão infinita em `\newcommand` | Limite de profundidade de expansão + diagnóstico `FE012` | `detects_recursive_macro_cycle_with_diagnostic_fe012` |
| Integridade da cadeia de suprimentos (CI) | `Cargo.lock` travado (`--locked`), `actions/checkout` fixado por SHA, verificação SHA-256 do pacote `pandoc` na CI | `.github/workflows/ci.yml` |

O carregador `--template` limita a descompressão a 16 MiB por entrada e 64 MiB no total. Rejeita caminhos inseguros e DTD nas partes importadas.

### Validação XML/OPC Tier 0

O módulo público [validator](../core/ooxml-emitter/src/validator.rs) aceita bytes de um DOCX em `validate_docx`, um ZIP aberto em `validate_archive` ou uma parte XML em `validate_xml`. A API devolve `Result<(), String>` com a primeira falha. Os testes OMML usam o mesmo parser Rust, `roxmltree 0.20`, como dependência de desenvolvimento.

O perfil do DocTeX exige o documento principal em `word/document.xml` e estilos em `word/styles.xml`. A leitura confere a cobertura de tipos, segue os vínculos da raiz e verifica cada arquivo de relacionamentos no escopo da parte de origem. Exige caminhos internos relativos canônicos sem escapes URI. Alvos externos nunca são acessados. Cada parte XML deve usar UTF-8 sem DTD, com até 64 MiB e um milhão de nós no pacote.

Os testes conferem namespaces, pares de bookmarks por parte, IDs de desenho únicos no pacote, estilos e referências de seção. A verificação não cobre XSD, renderização nem atualização de campos pelo Word. O diagnóstico independente `scripts/doctor.sh` ainda executa `xmllint` no Linux.

---

## 8. Estratégia de Testes, Qualidade e CI Multiplataforma

### 8.1 Testes em dois níveis
1. **Nível 1 — Isolamento por elemento e contratos:**
   - Micro-fixtures em [`tests/elements/`](../tests/elements/) (1 família textual por pasta, ex.: `m01_paragraphs_and_headings`, `m05_tables_booktabs`).
   - Testes unitários por crate (`ir`, `tex-runner`, `graphics`, `frontend-tex`, `math-omml`, `cli`).
   - Contratos críticos de aninhamento em [`core/ooxml-emitter/tests/nesting_contracts.rs`](../core/ooxml-emitter/tests/nesting_contracts.rs).
2. **Nível 2 — Integração realista (`tests/fixtures/01..05/`):**
   - `01-minimal`: artigo enxuto com seções, matemática e tabela.
   - `02-graphics-tikz`: múltiplos diagramas TikZ compilados em paralelo → SVG + PNG 2×.
   - `03-academic-full`: artigo completo com teoremas, provas, notas de rodapé, listas e BibTeX (`refs.bib`).
   - `04-advanced-templates`: ambientes `align` multilinhas, tabelas `vMerge`, perfis ABNT e IEEE.
   - `05-corporate-report`: classe `report`, capa dedicada, `TOC`/`LOT`, `fancyhdr`, `xcolor`/`colortbl`, `longtable`, `tabularx` e perfil `CorporateReport`.

### 8.2 Matriz de Integração Contínua (`.github/workflows/ci.yml`)

Cada push/PR passa obrigatoriamente por **3 sistemas operacionais**:

| Runner | Formatação & Clippy (`-D warnings`) | Compilação total (`--no-run`) | Testes executados |
| --- | :---: | :---: | --- |
| `ubuntu-24.04` | ✅ | ✅ | **Suíte completa** (TeX Live + Pandoc 3.14 + `xmllint` + `scripts/doctor.sh`) |
| `macos-latest` | ✅ | ✅ | Unitários multiplataforma + `tex2docx-math-omml` + `tex2docx-ooxml-emitter` em Rust puro |
| `windows-latest` | ✅ | ✅ | Unitários multiplataforma (`ir`, parsers, `cli`, extrator `graphics`, `frontend-tex`) + `tex2docx-math-omml` + `tex2docx-ooxml-emitter` |

---

## 9. Implementado vs. Planejado (Fases 2.5–3)

Para manter rigor técnico entre o estado atual e o roadmap ([`docs/ROADMAP.md`](ROADMAP.md)):

| Área | Implementado e validado na `main` | Planejado (Issues abertas / próximas ondas) |
| --- | --- | --- |
| **Core & Modularidade** | 7 crates Rust, IR v1 validada por JSON Schema, submódulos `elements/` (Onda 0 / ADR 0003) | Expansão incremental dos módulos abertos `M08`, `M10`, `M13`, `M15`, `M16`, `M18`, `M23–M25`, `M27–M28` |
| **Gráficos (`M04b`/`M06`)** | `tikzpicture` e `tikz-cd` em paralelo → `dvisvgm --no-fonts` (SVG) + `resvg` (PNG 2×); PNG/JPEG nativos | **Issue #11:** `pgfplots` completo, figuras `.pdf`/`.eps` (via `pdftocairo`/`dvisvgm`), `\graphicspath`, `wrapfig` e `landscape` |
| **Validação OPC/XML** | Validação nativa Tier 0 nos três sistemas, proteção de `--template`, `tex2docx validate`, relatório v2 e `--json` | — |
| **Motor TeX & Corpus** | Detecção automática de TeX Live / MacTeX / MiKTeX / TinyTeX; `.aux`/`.bbl`/`.log`/`layout_probe` e instalação opt-in de pacotes CTAN | **Issue #14:** corpus real (arXiv/relatórios) e métricas de regressão • Frontends alternativos (`LaTeXML`/`latexml-oxide`/`luamml`) |
| **Interface & Distribuição** | CLI `tex2docx` multiplataforma completa | **Issue #15:** aplicativo Desktop **Tauri v2** (`desktop/`) • **Issue #16:** empacotamento `.dmg` (fora da App Store), `.msi`/`.exe`, `.AppImage`/`.deb` |

---

## 10. Mapa da Documentação Relacionada

- [`README.md`](../README.md) — visão geral do projeto, instalação rápida e uso da CLI.
- [`AGENTS.md`](../AGENTS.md) — protocolo de desenvolvimento colaborativo, trilhas paralelas e *hotspots*.
- [`CONTRIBUTING.md`](../CONTRIBUTING.md) — guia passo a passo para contribuir com novos módulos textuais.
- [`docs/ELEMENTS_MATRIX.md`](ELEMENTS_MATRIX.md) — status atualizado das 38 unidades (`C1–C4` + `M01–M29`).
- [`docs/ROADMAP.md`](ROADMAP.md) — plano incremental em 3 fases e critérios de aceite.
- [`docs/adr/0001-core-architecture.md`](adr/0001-core-architecture.md) — decisão pelo núcleo em Rust + Tauri v2 + pipeline híbrido.
- [`docs/adr/0003-modular-elements-architecture.md`](adr/0003-modular-elements-architecture.md) — decisão pela modularização interna por elementos textuais.
- [`schemas/ir-v1.schema.json`](../schemas/ir-v1.schema.json) — contrato formal JSON Schema da IR Canônica v1.
