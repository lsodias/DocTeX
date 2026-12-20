# Roadmap de Desenvolvimento — DocTeX

O projeto **DocTeX** está dividido em **3 fases incrementais**, atendendo tanto **artigos científicos** quanto **relatórios corporativos e técnicos**, cada uma com entregáveis verificáveis e validação visual 1:1 contra PDFs compilados antes de avançar.

---

## Fase 1 — MVP Funcional (CLI + Pipeline Base + IR Canônica)

**Objetivo:** Compilar documentos `.tex` reais (artigos simples/médios com seções, tabelas, citações e equações) em `.docx` limpos e editáveis via CLI, validando de ponta a ponta a **IR Canônica** e o **Emissor OOXML**.

### Entregáveis Técnicos
1. **Contrato da IR (`schemas/ir-v1.schema.json` + `core/ir`):**
   - Estruturas tipadas para metadados, blocos, inlines, tabelas, equações, referências e diagnósticos.
   - Serialização/desserialização JSON para depuração (`doctex inspect main.tex`).
2. **Runner TeX básico (`core/tex-runner`):**
   - Detecção automática de `lualatex` (TeX Live / MacTeX / MiKTeX / TinyTeX).
   - Execução isolada (`--no-shell-escape`, timeout, diretório temporário) para extração do `.aux` e `.bbl`.
3. **Frontend v1 (`core/frontend-tex`):**
   - Integração inicial via Pandoc JSON AST enriquecido com o mapa de rótulos do `.aux` e bibliografia do `.bbl`.
   - Resolução de `\input` / `\include`.
4. **Matemática e Emissor v1 (`core/math-omml` + `core/ooxml-emitter`):**
   - Geração de `.docx` usando template base em `templates/`.
   - Texto, títulos hierárquicos, listas, notas de rodapé, tabelas simples, imagens raster (PNG/JPG) e equações **OMML editáveis**.
5. **CLI inicial (`core/cli`):**
   - Comando `doctex compile main.tex -o output.docx [--template ...] [--report report.json]`.

### Critério de Aceite da Fase 1
- Todos os documentos em `tests/fixtures/` (01-minimal e casos básicos) compilam sem erro no macOS, Windows e Linux.
- Os arquivos `.docx` abrem sem alertas de reparo no Microsoft Word e LibreOffice.
- Equações inline e display são 100% editáveis no editor nativo de equações do Word (OMML).

---

## Fase 2 — Fidelidade Editorial & Pipeline Híbrido Completo

**Objetivo:** Resolver os "últimos 10%" que impedem artigos científicos e relatórios empresariais reais de saírem prontos para entrega ou revisão colaborativa no Word.

### Entregáveis Técnicos
1. **Numeração Dinâmica Real (`core/ooxml-emitter`):**
   - Campos Word nativos `SEQ` para equações, figuras, tabelas e teoremas (com opção de reinício por seção).
   - `Bookmarks` vinculados às chaves `\label{...}` e campos `REF` para `\ref`, `\eqref`, `\autoref` e `\cref`.
   - Alinhamento editorial de equações numeradas (número alinhado à direita).
2. **Externalização Vetorial de Gráficos (`core/graphics`):**
   - Extração automática de `tikzpicture`, `pgfplots`, `tikz-cd` e inclusão de PDFs/EPS.
   - Compilação paralela `standalone` + `dvisvgm --no-fonts` (SVG) + rasterização PNG 2× (`resvg`).
   - Emissão de `asvg:svgBlip` + fallback PNG no `.docx`.
3. **Frontend Avançado, Relatórios Corporativos & Robustez Matemática (Etapa 2.4):**
   - Interface plugável `trait TexFrontend` (preparada para `LaTeXML` / `latexml-oxide` e `LuaLaTeX + luamml`) + expansor de macros personalizadas (`\newcommand`, `\renewcommand`, `\DeclareMathOperator`).
   - Recursos essenciais de **relatórios corporativos e técnicos**: classe `report` (`\chapter`, quebras `\newpage`/`\clearpage`), Sumário e listas nativas (`\tableofcontents` → campo Word `TOC`, `\listoffigures`, `\listoftables`), cabeçalhos/rodapés personalizados (`fancyhdr`), cores (`xcolor` / `\textcolor` / `\rowcolor` / `\cellcolor`), tabelas longas (`longtable`, `tabularx`), gráficos `pgfplots` e inclusão de figuras `.pdf`/`.eps`.
   - Cobertura estendida do `core/math-omml` para ambientes `align`, `gather`, `cases`, `split`, delimitadores extensíveis e macros matemáticas comuns.
   - Tabelas complexas (`multirow`, `multicolumn`, `booktabs`, `longtable`).
4. **Perfis de Estilo (`templates/`):**
   - Modo padrão fiel 1:1 ao PDF + templates prontos e testados: Padrão Acadêmico, ABNT, IEEE e Relatório Corporativo.
5. **Gerenciador de TinyTeX (`core/tex-runner` + `scripts/`):**
   - [Instalação pessoal do TinyTeX com SHA-256](../scripts/README.md#tinytex-pessoal), diagnóstico da distribuição ativa e instalação opt-in de pacotes CTAN via `--install-missing-packages` para arquivos `.sty` e `.cls` ausentes no `.log`.

### Critério de Aceite da Fase 2
- Inserir uma nova equação no meio do `.docx` no Word e executar **Selecionar Tudo + `F9`** atualiza corretamente toda a numeração e todas as referências cruzadas sem quebras.
- Diagramas TikZ/PGFPlots exibem nitidez vetorial no Microsoft 365 e mantêm visualização íntegra via fallback PNG em visualizadores antigos.
- Artigos reais com bibliografia BibTeX/BibLaTeX preservam citações e lista de referências sem perda silenciosa.

---

## Fase 3 — Qualidade Automatizada, Interface Desktop e Distribuição

**Objetivo:** Transformar o compilador em um software maduro, confiável e acessível para usuários finais nos três sistemas operacionais.

### Entregáveis Técnicos
1. **Bateria de Regressão sobre Corpus Real (`tests/corpus/` + `tests/validators/`):**
   - Suíte automatizada com dezenas/centenas de artigos compiláveis (ex.: arXiv).
   - Validação automática:
     - Conformidade XML/OPC do `.docx` (zero avisos de corrupção);
     - Conferência de 100% dos números de equações, figuras, tabelas, teoremas e referências contra o `.aux` oficial;
     - Detecção de regressões silenciosas em CI.
2. **App Desktop Multiplataforma (`desktop/` — Tauri v2):**
   - Drag-and-drop de arquivos `.tex` ou pastas de projeto.
   - Seletor de template `.docx`, opções de compilação e status em tempo real de cada etapa do pipeline.
   - **Painel de Diagnóstico:** lista clicável de avisos (pacotes não mapeados, macros desconhecidas, limitações OMML) com arquivo e linha de origem.
   - Assistente integrado de configuração do motor TeX (detecta instalação existente ou instala TinyTeX com 1 clique).
3. **Empacotamento e Release Multiplataforma (`scripts/`):**
   - macOS: `.dmg` universal (Apple Silicon + Intel) assinado e notarizado.
   - Windows: instalador `.msi` / `.exe`.
   - Linux: `.AppImage` e `.deb`.
   - Distribuição separada do binário CLI (Homebrew, Winget, Cargo/GitHub Releases).

### Critério de Aceite da Fase 3
- Zero alertas de reparo no Word (macOS e Windows), LibreOffice e Google Docs sobre todo o corpus de regressão.
- Taxa de fidelidade de referências cruzadas ≥ 99% nos artigos compiláveis do corpus.
- Instalação e primeira compilação funcionando em máquina limpa (sem LaTeX pré-instalado) em menos de 3 minutos via TinyTeX.
