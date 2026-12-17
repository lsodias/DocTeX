# `core/` — Motor Compilador **DocTeX** (`doctex`)

Este diretório concentra todo o compilador desacoplado de interface gráfica, organizado em módulos independentes (workspace Rust recomendado):

| Módulo | Fase | Responsabilidade |
| --- | --- | --- |
| `ir/` | Fase 1 | Tipos da Representação Intermediária Canônica (`schemas/ir-v1.schema.json`), serialização JSON e utilitários de inspeção. |
| `tex-runner/` | Fase 1–2 | Descoberta de TeX Live/MacTeX/MiKTeX/TinyTeX, execução isolada de `LuaLaTeX` (`--no-shell-escape`, timeout) e parsers de `.aux`, `.bbl` e `.log`. |
| `frontend-tex/` | Fase 1–2 | Pré-processador (`\input`, extração de marcadores TikZ) e adaptadores plugáveis (Pandoc JSON AST na Fase 1; LaTeXML / `latexml-oxide` / `luamml` na Fase 2). |
| `math-omml/` | Fase 1–2 | Tradutor de matemática (Presentation MathML / LaTeX) para OMML nativo do Microsoft Word com tratamento de casos-limite e diagnósticos. |
| `ooxml-emitter/` | Fase 1–2 | Geração de pacotes `.docx` sobre templates: texto, estilos, tabelas, equações OMML, campos dinâmicos `SEQ`/`Bookmark`/`REF` e imagens `asvg:svgBlip` + PNG. |
| `graphics/` | Fase 2 | Compilação `standalone` de ambientes `tikzpicture`, `pgfplots`, `tikz-cd` e PDF/EPS → `dvisvgm --no-fonts` (SVG) + fallback PNG 2× (`resvg`). |
| `cli/` | Fase 1 | Binário de linha de comando (`doctex compile`, `doctex inspect`, `doctex doctor`, `doctex install-fonts`). |
