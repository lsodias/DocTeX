# ADR 0003: Arquitetura Modular por Elementos Textuais do LaTeX (`C1–C4` + `M01–M29`)

- **Status:** Aceito (Onda 0 — Issue #18)
- **Data:** 2026-12-18
- **Autores:** `@lsodias` e equipe DocTeX
- **Relacionados:** [ADR 0001](0001-core-architecture.md), [Matriz de Módulos](../ELEMENTS_MATRIX.md), [CONTRIBUTING.md](../../CONTRIBUTING.md)

---

## 1. Contexto

O DocTeX já consolidou sua espinha dorsal de 7 crates Rust (`ir`, `tex-runner`, `graphics`, `frontend-tex`, `math-omml`, `ooxml-emitter` e `cli`) e um pipeline funcional capaz de gerar documentos `.docx` nativos e fiéis ao PDF produzido pelo `LuaLaTeX`.

Com a entrada de múltiplos colaboradores (usando diferentes agentes de desenvolvimento) e o objetivo de abrir o projeto para contribuições da comunidade open-source, dois arquivos concentraram grande parte das regras de elementos textuais:

- `core/ooxml-emitter/src/document_xml.rs` (~2.500 linhas)
- `core/frontend-tex/src/pandoc.rs` (~1.600 linhas)

Essa concentração transforma qualquer nova funcionalidade textual em um *hotspot* propenso a conflitos de merge e dificulta evoluir e testar elementos LaTeX isoladamente.

---

## 2. Decisão Arquitetural

Adotar a **Taxonomia Modular de 38 Unidades** — **4 módulos de núcleo transversal (`C1–C4`)** e **34 módulos textuais organizados em 29 famílias (`M01–M29`)** — com **duas diretrizes pragmáticas**:

### 2.1 Modularização interna às 7 crates existentes (sem explosão de crates)

Mantemos as **7 crates de núcleo** e organizamos os elementos textuais como **submódulos internos coesos** espelhados entre o frontend e o emissor OOXML:

```text
core/
├── ir/                      # Contrato canônico versionado (schemas/ir-v1.schema.json)
├── tex-runner/              # C3: Ground truth real via LuaLaTeX + BibTeX (.aux/.bbl/layout_probe)
├── graphics/                # M06 / M04b: Subsistema Imager (TikZ/PGFPlots/PDF/EPS -> SVG + PNG)
├── math-omml/               # M17: Tradutor nativo LaTeX Math -> OMML
├── frontend-tex/src/
│   ├── preprocess.rs        # C1: Inclusões (\input/\include) com guarda de ciclos
│   ├── macros.rs            # C1: Expansor de macros e \DeclareMathOperator
│   ├── pandoc.rs            # Orquestrador fino (AST -> IR)
│   └── elements/            # Submódulos por elemento textual (M01..M29)
│       ├── metadata.rs      # M07 (título, autores, data, classe, resumo)
│       ├── tables.rs        # M05a/M05b (booktabs, longtable, tabularx, colortbl)
│       ├── figures.rs       # M04a/M04b (figure, imagens standalone, dimensões)
│       ├── citations.rs     # M22 (citações e resolução .bbl)
│       └── theorems.rs      # M14 (teoremas, lemas, definições, provas)
└── ooxml-emitter/src/
    ├── emitter.rs           # C4: Empacotador OPC/ZIP e propriedades globais
    ├── parts.rs             # C4: Partes estruturais ECMA-376 Transitional
    ├── template.rs          # C4: Perfis editoriais e fidelidade 1:1 do TeX
    ├── document_xml.rs      # Orquestrador fino (<w:body>, EmitState, despacho Block)
    └── elements/            # Emissores OOXML isolados por elemento textual
        ├── sections.rs      # M03 / M09 (w:sectPr, titlePg, plain/fancyhdr, float page)
        ├── metadata.rs      # M07 / M22 (bloco de título e bibliografia)
        ├── toc.rs           # M02a / M02b (TOC, LOF, LOT com prévia em cache)
        ├── figures.rs       # M04a / M04b / M06 (DrawingML + asvg:svgBlip + PNG)
        ├── math.rs          # M17 (equações numeradas e alinhamento align)
        ├── tables.rs        # M05a / M05b (grelha 2D, vMerge, booktabs, tabularx)
        └── fields.rs        # M01c / M20 / M21 (SEQ, REF, bookmarks, runs e cores)
```

### 2.2 Preservar `LuaLaTeX` como oráculo de *ground truth* em `C3`

Ao contrário de conversores puramente simbólicos (como LaTeXML ou plasTeX), o DocTeX **não reescreve o motor tipográfico TeX em memória**. Continuamos usando o `LuaLaTeX` real em diretório temporário isolado (`core/tex-runner`) para extrair:

- Geometria real de página, margens, `\textwidth`, `\parindent`, fonte e rótulos localizados (`layout_probe.rs`);
- Numeração e páginas exatas de capítulos, seções, equações, figuras, tabelas e teoremas (`.aux`);
- Bibliografia compilada (`.bbl`) e, nas próximas ondas, `.ind`, `.gls`, `.loa`, `.thm` e `.out`.

Os módulos textuais **nunca** fazem parsing bruto isolado do `.tex` nem serializam um `.docx` próprio: todo módulo entra pelo pipeline unificado `Pré-processamento (C1) → Frontend/IR (C2/IR) → Resolução (C3) → Assets externos (M04b/M06) → Emissão OOXML (C4)`.

---

## 3. Contratos de Aninhamento Crítico

Defeitos recorrentes em conversores `.tex → .docx` ocorrem nos cruzamentos entre elementos. Todo módulo deve respeitar e testar explicitamente:

1. **Nota de rodapé (`M19`) em tabela (`M05a`) ou legenda (`M04a`/`M05b`):** âncora registrada inline com corpo diferido sem corromper `word/footnotes.xml`.
2. **Matemática (`M17`) ou caixas (`M13`) dentro de células de tabela (`M05a`):** escopo isolado por célula para que `$` ou delimitadores não vazem entre colunas.
3. **Matemática (`M17`) ou referências (`M20`) em títulos (`M01b`) e Sumário (`M02a`):** árvore rica no corpo e texto plano seguro em bookmarks/propriedades (`\texorpdfstring`).
4. **Listas (`M11`) e blocos múltiplos em notas de rodapé (`M19`):** `Inline::Footnote` carrega `Vec<Block>` arbitrário sem truncar o conteúdo.
5. **Citações (`M22`) ou matemática (`M17`) dentro de gráficos `TikZ`/`pgfplots` (`M06`):** micro-preâmbulo isolado no `standalone` com `\textwidth` real e bibliotecas herdadas.
6. **Campos compostos em classes com capítulos (`M01b` + `M20`):** `SEQ <tipo> \* ARABIC \s 1` combinado ao prefixo de capítulo dentro do mesmo bookmark.
7. **Sem alerta de abertura no Word (`C4` + `M02a`):** `word/settings.xml` não inclui `<w:updateFields w:val="true"/>`; resultados de `SEQ`, `REF` e prévias de `TOC`/`LOF`/`LOT` são pré-calculados em cache.

---

## 4. Estratégia de Testes em Dois Níveis

- **`tests/elements/<mXX-slug>/` (Micro-fixtures isoladas):** 1 elemento textual por pasta, usadas para desenvolver e validar cada feição isoladamente com testes determinísticos multiplataforma.
- **`tests/fixtures/` (`01..05+` — Integração completa):** documentos completos combinando múltiplos elementos para garantir que a orquestração do DocTeX mantém fidelidade 1:1 ao PDF de referência.

---

## 5. Consequências

- **Positivas:** contribuidores humanos e agentes IA conseguem implementar novos módulos (`M08`, `M13`, `M16`, `M23`, `M24`, etc.) em PRs curtos e independentes, com risco mínimo de conflito de merge.
- **Custo controlado:** refatoração puramente estrutural nesta Onda 0 (zero alteração na IR v1 e zero regressão nos 58 testes existentes).
