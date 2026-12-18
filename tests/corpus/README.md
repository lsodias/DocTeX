# Corpus de regressão do DocTeX

A auditoria confronta os números produzidos pelo LuaLaTeX com os marcadores e campos gravados no DOCX. O conjunto inicial contém quatro documentos de autoria própria, escritos para o DocTeX. Os textos, dados ilustrativos, desenhos e fontes LaTeX são originais do projeto, sob a mesma licença MIT do workspace Rust. O arquivo BibTeX contém apenas dados bibliográficos de uma obra citada. Nenhum artigo de terceiros foi incorporado.

| Caso | Cobertura principal | Rótulos | Campos REF |
| --- | --- | ---: | ---: |
| [Fila de atendimento](01-artigo/main.tex) | Artigo, resumo, seções, `align`, `cases`, teorema, prova, figura, `booktabs`, BibTeX, `ref`, `eqref` e `autoref` | 9 | 10 |
| [Manutenção preventiva](02-relatorio/main.tex) | `report`, capítulos, sumário, `fancyhdr`, `xcolor`, `longtable`, `tabularx`, duas caixas M13 e numeração por capítulo | 4 | 4 |
| [Calibração de pressão](03-vetores/main.tex) | TikZ, PGFPlots e PDF vetorial gerado de [bancada.tex](03-vetores/figuras/bancada.tex), incluído por `graphicspath` e `includegraphics` | 3 | 3 |
| [Precipitação diária](04-protocolo/main.tex) | Português em UTF-8, `newcommand`, `DeclareMathOperator`, nota de rodapé e listas aninhadas | 3 | 3 |

## Execução local

Use Rust estável com Cargo, Pandoc 3.14, LuaLaTeX, BibTeX, dvisvgm e Poppler (`pdftocairo`). Instale antes da execução os pacotes TeX para AMS, hyperref, booktabs, TikZ, PGFPlots, standalone, graphicx, xcolor, fancyhdr, longtable, tabularx e tcolorbox. O fluxo de [CI do corpus](../../.github/workflows/corpus-regression.yml) lista os pacotes do Ubuntu.

- **macOS** — use MacTeX e inclua `/Library/TeX/texbin` no PATH do terminal. Instale Pandoc e Poppler.
- **Linux** — use TeX Live com os pacotes de fontes e gráficos e o Poppler da distribuição.
- **Windows** — use PowerShell com Rust MSVC, TeX Live, Pandoc e Poppler no PATH. Em MiKTeX, prepare antes os pacotes e desative a instalação automática para uma execução offline.

Na raiz do checkout, os mesmos comandos funcionam nos três sistemas. Prepare o cache com `cargo fetch --locked` dentro de `core/` uma única vez se as crates ainda não estiverem disponíveis. O auditor usa o binário construído pelo Cargo e não exige uma instalação global do DocTeX.

```sh
cd core
cargo run --offline --locked --bin tex2docx -- doctor
cargo test --offline --locked -p tex2docx-cli --test corpus_regression -- --include-ignored --nocapture
```

Para executar apenas os testes sintéticos, omita `--include-ignored`. O teste completo é marcado como ignorado na execução comum do workspace. O workflow independente roda às segundas-feiras às 05h17 UTC, por acionamento manual e em pushes que mudam o corpus, o auditor ou seu workflow. A preparação da CI instala ferramentas e baixa crates antes da execução offline.

## Resultado e diagnóstico

A última linha do resumo identifica o arquivo `audit.json`. Cada execução cria uma pasta exclusiva no diretório temporário do sistema. Ali ficam também os fontes copiados, o PDF auxiliar, o `official.aux`, o `result.docx` e o `v2.json` de cada caso. Para escolher outro destino para o JSON consolidado, defina `DOCTEX_CORPUS_REPORT` com um caminho absoluto em pasta temporária existente. A CI publica o artefato `auditoria-corpus` por 14 dias, inclusive se a auditoria encontrar regressões.

1. O runner executa o LuaLaTeX independentemente da CLI, com shell escape desativado, e entrega o conteúdo original do `.aux`. Se há bibliografia, exige também o resultado do BibTeX.
2. O teste executa `tex2docx compile main.tex -o result.docx --report v2.json --report-schema v2` e chama `validate_docx` nos bytes gravados. O resultado Tier 0 deve concordar com o relatório v2.
3. O auditor percorre `word/document.xml` por namespace, associa os limites de cada marcador pelo ID e recompõe as instruções dos campos complexos. A chave e o número vêm do `.aux`. Cada número visível deve corresponder ao valor oficial. Seções e capítulos usam o número diretamente. Equações, figuras, tabelas e teoremas exigem um único `SEQ` do tipo correto dentro do marcador. Em um relatório, o número `1.1` pode combinar o prefixo `1.` com o resultado `1` de `SEQ Table` reiniciado por capítulo.
4. Cada `REF` precisa apontar para o marcador correto e conter o número esperado. O [manifesto](expected.json) fixa a quantidade de referências por chave para detectar até a perda de uma entre várias referências. O teste também exige os pares SVG e PNG das figuras.

`aux_label_match_rate` é a razão entre rótulos aprovados e o total auditado, de 0 a 1. O resumo global soma as contagens antes da divisão. Uma chave prevista que desapareça do próprio `.aux` conta como falha. Um documento não compilado não recebe crédito. O JSON distingue `opc_valid`, `opc_errors` e `opc_not_checked` e apresenta `gaps` por documento, diagnósticos por severidade e tempos de frontend, emissão e validação em milissegundos. Os tempos variam entre execuções e não definem a aprovação.

A execução falha com lacunas, erros de compilação, diagnósticos de erro ou validação OPC incompleta. A auditoria examina valores salvos pelo emissor. A atualização de campos com F9 e a comparação visual no Word são verificações separadas.

## Como adicionar um documento

1. Crie uma pasta com nome ASCII alfanumérico, hífen ou sublinhado e um `main.tex` autocontido em UTF-8. Documente aqui a autoria e a licença. Use datas e dados fixos.
2. Inclua apenas fontes `.tex` e `.bib`. Cada `.tex` em `figuras/` é compilado como documento independente para PDF temporário. Evite recursos remotos, execução de shell e caminhos absolutos.
3. Cadastre a pasta em `expected.json` e liste todas as chaves com a contagem de referências esperada. Use `sec:` ou `ch:`, `eq:`, `fig:`, `tab:` e `thm:` para os cinco tipos auditados. Use zero apenas para uma chave deliberadamente sem referências. Tipos desconhecidos são apontados como lacunas.
4. Execute a suíte completa, revise o JSON e confira o diff. Não versione PDF, DOCX, AUX, arquivos de build ou relatórios.
