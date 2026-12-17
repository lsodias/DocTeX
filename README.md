# DocTeX — Compilador LaTeX → DOCX (`doctex`)

Compilador **open-source, gratuito e multiplataforma (macOS, Windows e Linux)** de código-fonte **LaTeX (`.tex`) para Microsoft Word (`.docx`)** com fidelidade visual 1:1 para **artigos científicos e relatórios corporativos**.

> **Foco do projeto:** Compilar diretamente projetos `.tex` para `.docx` nativo — com equações **OMML** editáveis, numeração e referências cruzadas dinâmicas (`SEQ`/`Bookmark`/`REF`), bibliografia resolvida e gráficos vetoriais (`SVG + PNG`) — usando o motor TeX real como fonte de verdade (*ground truth*).

## Documentação Principal

- [Visão Geral e Convite para Colaboração](docs/VISAO_GERAL_CONVITE.md) — Resumo executivo do estado atual, arquitetura, roadmap e proposta de interface (também disponível em [PDF](docs/apresentacao/doctex-convite.pdf) e [DOCX](docs/apresentacao/doctex-convite.docx)).
- [Arquitetura do Sistema](docs/ARCHITECTURE.md) — Pipeline híbrido, IR Canônica, Emissor OOXML e estratégia multiplataforma.
- [Roadmap por Fases](docs/ROADMAP.md) — Plano incremental (Fase 1: MVP, Fase 2: Fidelidade Editorial & Relatórios, Fase 3: Qualidade & Desktop).
- [ADR 0001 — Arquitetura Base](docs/adr/0001-core-architecture.md) — Justificativa da stack recomendada (Rust + Tauri v2) e alternativas avaliadas.
- [Análise Crítica de Referência](analise-critica/Conversa%CC%83o%20de%20LaTeX%20para%20DOCX.pdf) — Estudo técnico de viabilidade que fundamenta este projeto.

## Organização do Diretório

```text
DocTeX/
├── analise-critica/        # Estudo técnico original de viabilidade
├── docs/                   # Arquitetura, roadmap, ADRs e apresentação
│   ├── adr/                # Registros de decisões arquiteturais
│   ├── apresentacao/       # Documento de apresentação (TeX, PDF e DOCX)
│   └── assets/             # Diagrama de arquitetura e mockup de interface
├── schemas/                # Contratos de dados (JSON Schema da IR Canônica)
├── core/                   # Motor compilador (CLI + biblioteca modular)
│   ├── ir/                 # [Fase 1] Representação Intermediária Canônica (AST)
│   ├── tex-runner/         # [Fase 1-2] Execução isolada de LuaLaTeX/TinyTeX + parser .aux/.bbl
│   ├── frontend-tex/       # [Fase 1-2] Frontends plugáveis (Pandoc AST, LaTeXML, LuaMML) -> IR
│   ├── math-omml/          # [Fase 1-2] Tradutor MathML/LaTeX -> OMML (regras do Word)
│   ├── ooxml-emitter/      # [Fase 1-2] Emissor OOXML (.docx): OMML, SEQ/REF, svgBlip, estilos
│   ├── graphics/           # [Fase 2] Externalização TikZ/PGFPlots -> SVG (dvisvgm) + PNG
│   └── cli/                # [Fase 1] Binário de linha de comando (doctex)
├── desktop/                # [Fase 3] Interface gráfica multiplataforma (Tauri v2)
├── templates/              # [Fase 1-2] Templates .docx de estilos (Padrão, ABNT, IEEE, Corporativo)
├── tests/                  # [Fase 1-3] Fixtures .tex, corpus real e validadores OOXML
│   ├── fixtures/           # Casos controlados para desenvolvimento e CI (com PDFs de referência)
│   ├── corpus/             # Documentos reais (artigos e relatórios) para testes de regressão
│   └── validators/         # Verificação OOXML e conferência de rótulos contra .aux
└── scripts/                # Scripts de setup (TinyTeX), build e empacotamento
```

## Princípios de Engenharia

1. **Nunca confiar apenas em parsing estático:** O TeX é Turing-completo; contadores, macros e bibliografia são validados com compilação real (`LuaLaTeX`) em diretório isolado.
2. **Desacoplamento total via IR Canônica:** Frontends de leitura `.tex` são substituíveis; o Emissor OOXML só conhece a [IR Canônica](schemas/ir-v1.schema.json).
3. **Zero corrupção no Word:** Todo `.docx` gerado deve abrir sem avisos de reparo no Microsoft Word (macOS e Windows), LibreOffice e Google Docs, preservando atualização dinâmica (`F9`).
4. **Transparência ao autor:** Todo pacote não suportado, macro desconhecida ou limitação estrutural do OMML gera um diagnóstico explícito com linha/arquivo de origem, sem descarte silencioso.
