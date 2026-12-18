# Micro-Fixtures por Elemento Textual (`tests/elements/`)

Esta pasta reúne **micro-fixtures isoladas (Nível 1)** correspondentes aos módulos `M01–M29` definidos na [ADR 0003](../../docs/adr/0003-modular-elements-architecture.md) e acompanhados na [Matriz de Cobertura de Elementos](../../docs/ELEMENTS_MATRIX.md).

## Estratégia de Testes em 2 Níveis

1. **Nível 1 — Micro-fixtures por elemento (`tests/elements/mXX_<slug>/main.tex`):**
   - Cada fixture exercita **uma única família de elemento textual** (10 a 50 linhas de LaTeX).
   - Permite iterar rapidamente na fidelidade visual 1:1 (PDF vs. DOCX) sem ruído de outros módulos.
   - Deve compilar com pacotes padrão do TeX Live presentes na CI (`ubuntu-24.04`: `texlive-luatex`, `texlive-latex-extra`, `texlive-fonts-recommended`, `texlive-pictures`, `lmodern`). Evite dependências opcionais de idioma como `\usepackage[brazil]{babel}` que não estejam na imagem mínima da CI.

2. **Nível 2 — Fixtures integradas (`tests/fixtures/01..05/`):**
   - Documentos realistas completos (artigos acadêmicos, relatórios corporativos, multi-arquivo, TikZ, bibliografia) que testam a composição entre dezenas de elementos e páginas.

## Contratos de Aninhamento

Além das micro-fixtures LaTeX, os contratos estruturais críticos de aninhamento OOXML (ex.: notas de rodapé com múltiplos blocos dentro de células de tabela, OMML dentro de headings/tabelas, `SEQ \s 1` em capítulos de `report`, e fechamento obrigatório de `<w:tc>` com `<w:p>`) são validados de forma determinística em [`core/ooxml-emitter/tests/nesting_contracts.rs`](../../core/ooxml-emitter/tests/nesting_contracts.rs).

## Convenção ao Adicionar um Novo Módulo

Ao implementar um novo elemento `MXX`:
1. Crie `tests/elements/mXX_<nome>/main.tex`.
2. Adicione testes unitários no submódulo correspondente em `core/frontend-tex/src/elements/` e/ou `core/ooxml-emitter/src/elements/`.
3. Se o elemento interagir com contêineres (tabela, nota de rodapé, legenda, caixa, teorema), adicione um caso em `core/ooxml-emitter/tests/nesting_contracts.rs`.
4. Atualize o status em [`docs/ELEMENTS_MATRIX.md`](../../docs/ELEMENTS_MATRIX.md).
