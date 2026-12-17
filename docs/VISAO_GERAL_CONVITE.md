# DocTeX — Visão Geral do Projeto e Convite para Colaboração

O **DocTeX** (`doctex`) é um compilador **gratuito, open-source e multiplataforma** (**macOS, Windows e Linux**) escrito em **Rust** que traduz código-fonte `.tex` diretamente para `.docx` editável no Microsoft Word — sem passar por conversão de PDF. O foco é **fidelidade visual e editorial 1:1**, tanto para **artigos científicos** quanto para **relatórios corporativos e técnicos**.

---

## 1. Onde Estamos Hoje

O núcleo do compilador já está funcional em um workspace Rust com **7 crates**, **35/35 testes automatizados aprovados** (`0` avisos no `clippy`) e **4 documentos-referência validados 1:1** lado a lado contra seus PDFs originais no Microsoft Word.

| Módulo (Crate Rust) | Responsabilidade Principal | Status |
| :--- | :--- | :--- |
| `core/ir` | Contrato **IR Canônica v1** (JSON Schema + bookmarks determinísticos) | Validado |
| `core/tex-runner` | `LuaLaTeX` isolado (`.aux`, `.bbl`, margens, fontes e páginas reais) | Validado |
| `core/graphics` | TikZ em paralelo → SVG vetorial (`dvisvgm`) + PNG `4×` (`resvg`) | Validado |
| `core/frontend-tex` | Pré-processador `\input`/`\include`, Pandoc AST e reconciliação de floats | Validado |
| `core/math-omml` | Tradutor LaTeX Math → **OMML nativo** (100% editável no Word) | Validado |
| `core/ooxml-emitter` | Pacote OPC `.docx`, campos `SEQ`/`REF` (`F9`), `align`, `booktabs`, `vMerge` | Validado |
| `core/cli` | CLI `doctex` + instalador/normalizador OpenType de fontes CMU | Validado |

**Marcos técnicos já resolvidos:**
- **Tipografia 1:1 no Word:** instalação e normalização OpenType automática das fontes *Computer Modern Unicode* (`CMU Serif`, `CMU Typewriter Text` e `Latin Modern Math`) com peso/subfamílias compatíveis com Word (macOS/Windows).
- **Matemática e campos dinâmicos:** equações inline/display em OMML editável, sistemas `align` alinhados pelo `&`, contadores `SEQ`/`REF` atualizáveis via `F9` e bibliografia BibTeX/Biber.
- **Layout fiel ao PDF:** margens/entrelinhas extraídas do próprio `LuaLaTeX`, vetores TikZ (`asvg:svgBlip`), reposicionamento automático de floats via `.aux` e tabelas `booktabs` com `\multicolumn` / `\multirow`.

---

## 2. Arquitetura Híbrida

Em vez de reimplementar o motor TeX do zero ou converter PDFs, o **DocTeX** combina o **`LuaLaTeX` real como *ground truth*** (números, bibliografia, geometria e páginas) com uma **IR Canônica versionada** e um **emissor OOXML nativo em Rust**:

![Arquitetura do compilador DocTeX](assets/arquitetura-doctex.png)

---

## 3. O Que Falta Desenvolver (Frentes de Colaboração)

As próximas entregas cobrem relatórios empresariais completos, testes automatizados em escala e o aplicativo desktop — bem modulares para trabalhar em paralelo:

| Etapa | Entregáveis Principais | Stack / Foco |
| :--- | :--- | :--- |
| **2.4 — Relatórios & Macros** | `trait TexFrontend` plugável, `\newcommand`, `\chapter`, Sumário (`TOC`), `fancyhdr`, cores (`xcolor`/`colortbl`), `longtable`, `pgfplots` e figuras `.pdf` | Rust (Frontend / OOXML) |
| **2.5 — TinyTeX & CTAN** | Instalação sob demanda do TinyTeX e detecção/instalação de pacotes faltantes | Rust + Scripts |
| **3.1 — Corpus & QA** | Bateria de regressão automatizada comparando `.aux`, `.docx` e `.pdf` em lote | Rust / Python CI |
| **3.2 — App Desktop** | Interface nativa drag-and-drop conectada direto ao núcleo Rust | **Tauri v2** + TypeScript |
| **3.3 — Distribuição** | Empacotamento `.dmg` (macOS), `.msi` (Windows) e `.AppImage`/`.deb` (Linux) | CI/CD Multiplataforma |

---

## 4. Sugestão de Interface Desktop (Fase 3 — Tauri v2)

Para atender pesquisadores, engenheiros e equipes empresariais sem precisar usar o terminal, a proposta é uma interface limpa e leve em **Tauri v2**:

![Proposta de interface desktop DocTeX](assets/ui-mockup-doctex.png)

- **Arrastar e soltar (`.tex` ou pasta):** detecção automática de `LuaLaTeX` e fontes CMU no topo, com instalação 1-clique caso falte algo.
- **Pipeline transparente:** progresso das 5 etapas em tempo real, pré-visualização comparativa lado a lado (PDF vs. Word) e painel clicável de diagnósticos (arquivo + linha).
- **Saída flexível:** alternância instantânea entre **Fiel ao PDF (1:1)**, perfis editoriais (**ABNT**, **IEEE**) ou um **Template `.docx`** da própria empresa.
