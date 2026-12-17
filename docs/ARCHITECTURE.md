# Arquitetura do Compilador DocTeX (LaTeX → DOCX)

Este documento define a arquitetura técnica do **DocTeX**, compilador open-source e multiplataforma (**macOS, Windows e Linux**) focado exclusivamente na compilação de código-fonte `.tex` para `.docx` (artigos científicos e relatórios corporativos).

---

## 1. Visão Geral do Pipeline

O compilador adota uma **arquitetura híbrida em 4 estágios** centrada em uma **Representação Intermediária Canônica (IR)**:

```mermaid
flowchart LR
    TEX["Projeto LaTeX (.tex, .bib, imgs)"] --> RUN["1. TeX Runner (LuaLaTeX isolado)"]
    TEX --> GFX["2. Graphics Externalizer (TikZ / PGFPlots)"]
    TEX --> FE["3. Frontend TeX (AST / LaTeXML / Pandoc)"]

    RUN -->|".aux (rótulos/contadores) + .bbl (citas)"| MERGE["Normalização e Resolução"]
    GFX -->|"SVG (--no-fonts) + PNG 2x"| MERGE
    FE -->|"Estrutura + Matemática"| MERGE

    MERGE --> IR["Representação Intermediária Canônica (IR)"]
    IR --> MATH["Conversor Math -> OMML"]
    IR --> EMIT["4. Emissor Unificado OOXML"]
    TPL["Template .docx (Estilos)"] --> EMIT
    MATH --> EMIT

    EMIT --> DOCX["Saída .docx Nativo"]
    EMIT --> DIAG["Relatório de Diagnóstico (JSON/UI)"]
```

### Por que essa separação?
1. **Imunidade à troca de parser:** É possível iniciar com `Pandoc JSON AST + filtros/.aux` na Fase 1 e adicionar `LaTeXML` / `latexml-oxide` ou extração direta via `LuaLaTeX + luamml` na Fase 2 sem reescrever o gerador de Word.
2. **Qualidade editorial garantida no Emissor:** Toda a complexidade específica do Microsoft Word (OMML, campos `SEQ`/`Bookmark`/`REF`, `asvg:svgBlip`, estilos) fica concentrada em um único módulo fortemente testado.
3. **Mesmo núcleo na CLI e no Desktop:** O binário CLI (`core/cli`) e o aplicativo gráfico (`desktop/`) consomem exatamente a mesma biblioteca de compilação.

---

## 2. Stack Recomendada (Multiplataforma Open-Source)

| Camada | Tecnologia Recomendada | Justificativa |
| --- | --- | --- |
| **Core & CLI (`core/`)** | **Rust** (workspace multi-crate) | Binário nativo único para macOS (arm64/x86_64), Windows e Linux; zero dependência de runtime (sem Python/Node no usuário); tipagem rigorosa para IR e XML; paralelismo seguro para compilar vários diagramas TikZ simultaneamente; controle de subprocessos com timeout entre SOs. |
| **Desktop GUI (`desktop/`)** | **Tauri v2** (Rust + TypeScript/Svelte ou React) | Um único app multiplataforma, instalador leve (~10–20 MB), chama a biblioteca Rust diretamente sem servidor HTTP local, excelente suporte a drag-and-drop e sistema de arquivos. |
| **Motor TeX (Ground Truth)** | **MacTeX / TeX Live / MiKTeX detectado** + **TinyTeX** sob demanda | Aproveita instalação existente do usuário ou baixa um TinyTeX portável (~64 MB base + pacotes via `tlmgr` sem precisar de `sudo`/admin). |
| **Frontend TeX (Plugável)** | **Fase 1:** Pandoc CLI (JSON AST) + parser `.aux`/`.bbl`<br>**Fase 2:** `LaTeXML` / `latexml-oxide` e/ou `LuaLaTeX + luamml` | Entrega rápida no MVP e evolução limpa para máxima fidelidade em macros e matemática STEM. |
| **Matemática → OMML** | Módulo próprio `core/math-omml` (Presentation MathML → OMML) + opção `texmath` | Controle completo sobre limites oficiais do OMML no Word (entidades numéricas Unicode, fallback de matrizes com `rowspan`/`colspan`, `\over`, `\Bigl`, etc.). |
| **Vetorização Gráfica** | `standalone` + `LuaLaTeX` + `dvisvgm --no-fonts` + rasterizador PNG (`resvg` em Rust) | `resvg` gera o PNG 2× diretamente em Rust a partir do SVG sem depender de `pdftoppm`/Poppler externos. |

> **Nota sobre licença:** Por ser um projeto **open-source e gratuito**, o código próprio pode usar **MIT** ou **Apache-2.0** (ou **GPL-3.0** caso se decida embutir/vincular bibliotecas GPL como `texmath` diretamente no binário). Invocar ferramentas externas como `lualatex`, `dvisvgm`, `pandoc` ou `latexml` via processo isolado mantém a arquitetura limpa e flexível.

---

## 3. Detalhamento dos Módulos do `core/`

### 3.1 `core/ir` — Representação Intermediária Canônica
Define o modelo de dados único (espelhado em [`schemas/ir-v1.schema.json`](../schemas/ir-v1.schema.json)):
- **Metadados:** título, autores, afiliações, resumo, data, idioma.
- **Árvore de Blocos:** seções hierárquicas, parágrafos, listas, tabelas (com `rowspan`/`colspan`, alinhamento e `booktabs`), equações em bloco (`display math`) com rótulo e número resolvido, teoremas/ambientes numerados, figuras (SVG + PNG + legenda + rótulo), blocos de código, notas de rodapé e bibliografia.
- **Elementos Inline:** texto formatado, matemática inline, citações, referências cruzadas (`\ref`, `\eqref`, `\autoref`, `\cref`), hiperlinks.
- **Tabela de Símbolos (`.aux`):** mapa canônico `chave_label -> { tipo, numero_resolvido, titulo, contador }`.
- **Diagnósticos:** lista estruturada de avisos/erros (`severity`, `code`, `file`, `line`, `message`, `suggestion`).

### 3.2 `core/tex-runner` — Execução Isolada do Motor TeX
- Descobre automaticamente o executável `lualatex` (com fallback para `pdflatex`/`xelatex`), `biber`/`bibtex` e `dvisvgm` no PATH, caminhos padrão do SO (`/Library/TeX/texbin` no macOS, MiKTeX/TeX Live no Windows/Linux) ou no **TinyTeX** gerenciado pelo aplicativo.
- **Segurança multiplataforma:**
  - Sempre executa com `--no-shell-escape` e `-interaction=nonstopmode`.
  - Copia/monta um diretório temporário isolado de build.
  - Aplica `openout_any=p` e *timeout* configurável (ex.: 60s por passagem) para proteger contra loops infinitos no TeX.
- Extrai e interpreta:
  - `.aux`: `\newlabel`, contadores de seções, equações, figuras, tabelas e teoremas.
  - `.bbl`: entradas bibliográficas já formatadas pelo BibTeX/BibLaTeX (evitando perda em comandos como `\fullcite`, `\Citeauthor`, `\citetitle`).
  - `.log`: captura pacotes faltantes (para instalação opcional via `tlmgr`) e erros de compilação.

### 3.3 `core/frontend-tex` — Frontends Plugáveis de Leitura `.tex`
Interface comum `TexFrontend -> CanonicalIR`:
1. **Pré-processador comum:** resolve `\input`/`\include`, identifica blocos gráficos (`tikzpicture`, `pgfplots`, `tikz-cd`) substituindo-os por marcadores estáveis com ID, e normaliza macros problemáticas conhecidas.
2. **Backend A (Fase 1 — Pandoc AST):** invoca `pandoc -f latex -t json` (com `--citeproc` quando aplicável) e traduz o JSON AST para a IR Canônica, injetando rótulos reais do `.aux` e referências do `.bbl`.
3. **Backend B (Fase 2 — LaTeXML / `latexml-oxide`):** para documentos com macros matemáticas densas e pacotes STEM onde o Pandoc descarta conteúdo.
4. **Backend C (Pesquisa Fase 2+ — `LuaLaTeX + luamml`):** extração direta da árvore estrutural e MathML 3/4 gerados pelo próprio motor TeX (TeX Live 2025/2026).

### 3.4 `core/graphics` — Externalização e Vetorização
- Extrai cada ambiente `tikzpicture`, `pgfplots`, `tikz-cd` (e figuras externas `.pdf`/`.eps`) para um microdocumento `\documentclass[tikz,border=4pt]{standalone}` herdando apenas as bibliotecas/macros gráficas necessárias do preâmbulo.
- Compila em paralelo (`dvi`/`xdv`) e converte para SVG vetorial via `dvisvgm --no-fonts` (convertendo fontes em *paths* para não quebrar no Word).
- Gera fallback rasterizado **PNG em escala 2×** (ex.: via `resvg`) para compatibilidade garantida com todas as versões do Word.

### 3.5 `core/math-omml` — Tradução Matemática para OMML
Converte Presentation MathML / LaTeX Math para **OMML (`m:oMath` / `m:oMathPara`)** respeitando as limitações documentadas do Microsoft Word:
- Serializa exclusivamente entidades numéricas Unicode (nunca entidades nomeadas como `&alpha;`).
- Mapeia matrizes/alinhamentos (`align`, `gather`, `cases`, `bmatrix`) para `m:m` / `m:eqArr` sem depender de atributos ignorados pelo Word (`mlabeledtr`, `rowspan`/`colspan` em matrizes).
- Emite diagnóstico explícito quando uma construção matemática não possui equivalente nativo em OMML (ex.: `menclose` com notações não suportadas, variantes `bold-script`), aplicando degradação controlada.

### 3.6 `core/ooxml-emitter` — Emissor Unificado `.docx`
Gera o pacote OPC/ZIP `.docx` diretamente sobre um arquivo de referência em `templates/`:
- **Numeração Dinâmica Real:**
  - `SEQ` para cada classe de contador (ex.: `SEQ Equation \* ARABIC`, `SEQ Figure \* ARABIC`, `SEQ Table \* ARABIC`, `SEQ Theorem \* ARABIC`).
  - `w:bookmarkStart` / `w:bookmarkEnd` envolvendo o campo `SEQ` com ID determinístico derivado da chave `\label{...}`.
  - `REF <bookmark_id> \h` substituindo cada `\ref` / `\eqref`, com valor inicial pré-populado a partir do `.aux` (para exibir corretamente antes mesmo de o usuário pressionar `F9`).
- **Alinhamento de Equações Numeradas:** tabela sem bordas de 3 colunas (largura total, equação centralizada na coluna 2, número `(X)` alinhado à direita na coluna 3) ou parágrafos com tab stops centralizado e à direita.
- **Imagens Vetoriais:** insere `asvg:svgBlip` dentro de `<a:blip>` referenciando o SVG, mantendo o PNG 2× no relacionamento principal como fallback.
- **Estilos:** aplica estilos nomeados do template `.docx` (`Heading 1..N`, `Normal`, `Caption`, `Footnote Text`, `Bibliography`, etc.) para facilitar troca de formatação (ABNT, IEEE, Springer, Elsevier).

---

## 4. Considerações Multiplataforma (macOS, Windows e Linux)

| Aspecto | macOS | Windows | Linux |
| --- | --- | --- | --- |
| **Caminhos TeX padrão** | `/Library/TeX/texbin`, `~/Library/TinyTeX/bin/universal-darwin` | `C:\texlive\*\bin\windows`, `%LOCALAPPDATA%\Programs\MiKTeX`, `%APPDATA%\TinyTeX` | `/usr/bin`, `/usr/local/texlive/*/bin/*`, `~/.TinyTeX/bin/*` |
| **Distribuição Desktop** | `.dmg` universal (arm64 + x86_64), fora da App Store (evita bloqueio do App Sandbox ao `tlmgr`/TeX) | Instalador `.msi` / `.exe` (NSIS via Tauri) | `.AppImage`, `.deb`, `.rpm` |
| **Quebras de linha / caminhos** | POSIX (`/`), atenção à normalização Unicode NFD/NFC de nomes de arquivo no APFS | Windows (`\`), caminhos longos `\\?\`, evitar passar `\` bruto para comandos TeX (normalizar para `/` internamente) | POSIX (`/`) |
| **Validação de saída** | Microsoft Word for Mac + LibreOffice | Microsoft Word for Windows (referência oficial OMML/F9) | LibreOffice headless (em CI) + validador XSD OOXML |
