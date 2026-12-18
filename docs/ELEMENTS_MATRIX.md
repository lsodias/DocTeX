# Matriz de Módulos do Compilador DocTeX (`C1–C4` + `M01–M29`)

Painel vivo de cobertura das **38 unidades modulares** (4 módulos de núcleo transversal + 34 módulos textuais em 29 famílias), conforme definido no [ADR 0003](adr/0003-modular-elements-architecture.md).

**Legenda de status:**
- ✅ **Implementado:** funcional ponta a ponta com testes automatizados nos 3 SOs.
- 🟡 **Parcial:** núcleo funcional em produção, com extensões planejadas.
- ⬜ **Aberto:** ainda não iniciado (candidato ideal para novas Issues/PRs).

---

## Camada 0 — Módulos de Núcleo Transversal (`C1–C4`)

| ID | Módulo de Núcleo | Status | Onde vive no código | Issues / Próximos passos |
| --- | --- | :---: | --- | --- |
| **C1** | Léxico, Pré-processamento, Inclusões e Estado TeX | 🟡 | `core/frontend-tex/src/{preprocess,macros,report_directives,colors_and_tables}.rs` | Expandir condicionais `\if...`, `\def` e `sourcepos` por arquivo |
| **C2** | Máquina de Modos TeX e Primitivas de Caixa | 🟡 | `core/frontend-tex/src/frontend.rs` (`trait TexFrontend`), `core/math-omml/` | Evoluir digestor nativo plugável e caixas (`\parbox`, `\mbox`, `\phantom`) |
| **C3** | Registro de Contadores, Âncoras e Resolução Multi-passagem | 🟢 | `core/tex-runner/src/{runner,aux_parser,bbl_parser,layout_probe}.rs` | Estender leitura para `.ind`, `.gls`, `.loa`, `.thm`, `.out`; Issue #10 (TinyTeX) |
| **C4** | Empacotador OOXML/OPC, Estilos e `WriterState` | 🟢 | `core/ooxml-emitter/src/{emitter,parts,template,validator,document_xml}.rs` | Validador OPC nativo (#9) e hardening `--template` (#12) concluídos; falta Issue #13 (`validate`/`--json`) |

---

## Módulos Textuais (`M01–M29`)

| ID | Módulo Textual | Status | Onde vive no código | Próxima evolução / Issue |
| --- | --- | :---: | --- | --- |
| **M01a** | Parágrafos e prosa | ✅ | `ooxml-emitter/src/document_xml.rs`, `frontend-tex/src/pandoc.rs` | Fidelidade 1:1 (`\parindent`, justificação, `\baselineskip`) |
| **M01b** | Secionamento e hierarquia (`\part`..`\subparagraph`, `\chapter`) | ✅ | `ooxml-emitter/src/document_xml.rs`, `template.rs` | `w:outlineLvl`, capítulos `report` 1:1 |
| **M01c** | Formatação inline e microtipografia (`xcolor`, `\textsc`, etc.) | ✅ | `ooxml-emitter/src/elements/fields.rs`, `frontend-tex/src/colors_and_tables.rs` | Cobrir sublinhados especiais e `\linebreak` suave |
| **M02a** | Sumário (`\tableofcontents`) | ✅ | `ooxml-emitter/src/elements/toc.rs`, `report_directives.rs` | Campo `TOC` + prévia formatada com páginas do `.aux` + `TOCHeading` |
| **M02b** | Listas derivadas (`LOF`, `LOT`, `LOL`, `LOA`, Quadros) | 🟡 | `ooxml-emitter/src/elements/toc.rs` | `LOF`/`LOT` prontos; adicionar `LOL`, `LOA` e Lista de Quadros (ABNT) |
| **M03** | Cabeçalhos e rodapés dinâmicos (`fancyhdr`) | ✅ | `ooxml-emitter/src/elements/sections.rs`, `parts.rs` | `STYLEREF 1/2`, `PAGE`, `NUMPAGES`, `titlePg` (`plain` na 1ª página) |
| **M04a** | Flutuantes `figure`, subfiguras e legendas | 🟡 | `ooxml-emitter/src/elements/figures.rs`, `frontend-tex/src/elements/figures.rs` | `figure` + `SEQ Figure` prontos; adicionar `subfigure`/`subcaption` |
| **M04b** | Recursos de imagem estática (`\includegraphics`) | ✅ | `core/graphics/`, `frontend-tex/src/elements/figures.rs` | PNG/JPEG, `.pdf`/`.eps` → SVG + PNG, `\graphicspath`, extensão implícita e `width_fraction` |
| **M05a** | Grelhas, alinhamentos (`tabular`, `longtable`, `tabularx`, `colortbl`) | ✅ | `ooxml-emitter/src/elements/tables.rs`, `frontend-tex/src/elements/tables.rs` | `booktabs`, `vMerge`/`gridSpan`, `tblHeader`, `cantSplit`, larguras proporcionais |
| **M05b** | Flutuantes `table`/quadros e notas diferidas | 🟡 | `ooxml-emitter/src/elements/tables.rs` | Adicionar tipo semântico `Quadro` (ABNT) e notas diferidas em tabelas |
| **M06** | Subsistema Imager e gráficos vetoriais híbridos (`TikZ`, `tikz-cd`, `pgfplots`) | ✅ | `core/graphics/src/{extractor,compiler,rasterizer}.rs` | `TikZ`, `tikz-cd`, `pgfplots` (`\pgfplotsset` multilinha + `\textwidth` real) e `.pdf`/`.eps` → `SVG + PNG` |
| **M07** | Preâmbulo, Metadados e Bloco de Título | 🟡 | `frontend-tex/src/elements/metadata.rs`, `ooxml-emitter/src/elements/metadata.rs` | Emitir `docProps/core.xml` e `docProps/custom.xml` + `\texorpdfstring` |
| **M08** | Elementos Pré- e Pós-textuais (Perfil ABNT / `memoir` / `abntex2`) | 🟡 | `ooxml-emitter/src/template.rs` (`abnt.docx`) | Folha de rosto, folha de aprovação, dedicatória, paginação pré-textual oculta contada, apêndices/anexos |
| **M09** | Layout de Página, Seções, Colunas e Quebras | ✅ | `ooxml-emitter/src/elements/sections.rs`, `template.rs` | 1:1 com `layout_probe`, 2 colunas IEEE, `\newpage`/`\clearpage`; falta `multicol` arbitrário |
| **M10** | Numeração de Linhas (`lineno`) e Sobreposições (marcas d'água) | ⬜ | — | `w:lnNumType` em `w:sectPr` e marcas d'água em cabeçalho |
| **M11** | Listas (Itemizadas, Numeradas, Definição e Tarefas) | 🟡 | `ooxml-emitter/src/document_xml.rs`, `parts.rs` (`numbering.xml`) | `itemize`/`enumerate` prontos; adicionar `description`, aninhamento multi-nível e tarefas |
| **M12** | Citações em Bloco, Epígrafes e Verso (`LineBlock`) | 🟡 | `ooxml-emitter/src/template.rs` (`Quote`) | Adicionar `quotation`, epígrafes locais, verso e callouts |
| **M13** | Caixas de Destaque, Contentores e `minipage` (`tcolorbox`, `\fbox`) | ✅ | `frontend-tex/src/elements/callouts.rs`, `ooxml-emitter/src/elements/callouts.rs` | `tcolorbox`, `mdframed`, `framed`, `shaded` e `\fbox` com título, `colback`/`colframe` e blocos aninhados (falta `minipage` lado a lado) |
| **M14** | Teoremas, Definições, Provas e Ambientes Formais | ✅ | `frontend-tex/src/elements/theorems.rs`, `ooxml-emitter/src/document_xml.rs` | `amsthm`, `SEQ Theorem`, QED `□`; adicionar `w:keepLines` e `.thm` |
| **M15** | Código-Fonte, Verbais e Realce Sintático (`listings`/`minted`) | 🟡 | `ooxml-emitter/src/document_xml.rs` (`CodeBlock`) | Blocos `listings`/`minted`, indentação mínima relativa e `.lol` |
| **M16** | Algoritmos e Pseudocódigo (`algorithm2e` + `.loa`) | ⬜ | — | Tabela/parágrafos numerados com OMML inline e `.loa` |
| **M17** | Matemática (`Inline`, `Display`) e Emissor OMML | ✅ | `core/math-omml/`, `ooxml-emitter/src/elements/math.rs` | OMML nativo completo (`align`, `\operatorname*`, matrizes); adicionar *Math Forks* → `M06` |
| **M18** | Notação Especializada (Química, `siunitx`, Símbolos, CJK) | ⬜ | — | Suporte a `siunitx`, `mhchem` e hints `eastAsia` |
| **M19** | Notas de Rodapé, Notas de Fim e Notas de Margem | 🟡 | `ooxml-emitter/src/parts.rs` (`footnotes.xml`) | `footnotes.xml` pronto; adicionar notas diferidas em tabelas e `endnotes.xml` |
| **M20** | Rótulos, Referências Cruzadas e Âncoras | ✅ | `ooxml-emitter/src/elements/fields.rs` | Bookmarks determinísticos + `REF` + `SEQ \s 1`; adicionar `PAGEREF` e `cleveref` |
| **M21** | Hiperligações, URLs e Bookmarks de Navegação | ✅ | `ooxml-emitter/src/document_xml.rs` | `w:hyperlink` externo pronto; adicionar `\texorpdfstring` e links internos |
| **M22** | Citações Bibliográficas e Referências | 🟡 | `core/tex-runner/src/bbl_parser.rs`, `frontend-tex/src/elements/citations.rs`, `ooxml-emitter/src/elements/metadata.rs` | `BibTeX`/`.bbl` pronto; adicionar `biblatex`/`biber` e `abntex2cite` |
| **M23** | Índice Remissivo e Índice de Autoridades | ⬜ | — | Campos nativos `XE` e `INDEX` (e `TA`/`TOA`) |
| **M24** | Glossários, Abreviaturas, Siglas e Nomenclatura | ⬜ | — | Resolução em `C3` + listas ordenadas com hiperlinks internos |
| **M25** | Revisão, Comentários e Controle de Alterações (`changes`, `todonotes`) | ⬜ | — | `comments.xml`, `w:ins`, `w:del` |
| **M26** | Internacionalização, BiDi e Tipografia Regional | 🟡 | `core/tex-runner/src/layout_probe.rs`, `ooxml-emitter/src/emitter.rs` | `<w:lang>` e rótulos via `babel`; adicionar BiDi/RTL e CJK |
| **M27** | Campos Dinâmicos, Formulários e Inclusões Externas (`pdfpages`) | ⬜ | — | `DATE`/`FILENAME`/`DOCVARIABLE` e inclusão de PDF |
| **M28** | Apresentações (`beamer`) e Classes Especializadas (Plugins) | ⬜ | — | Arquitetura de plugins de classes/pacotes |
| **M29** | *Raw TeX* e Política de Fallback | 🟡 | `core/ir/` (`Diagnostic`) | Diagnósticos estruturados ativos; adicionar 4 modos configuráveis de fallback |

---

## Como contribuir com um módulo

Veja o guia prático passo a passo em [CONTRIBUTING.md](../CONTRIBUTING.md) e escolha qualquer módulo ⬜ ou 🟡 com Issue aberta!
