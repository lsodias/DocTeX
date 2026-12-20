# DocTeX — Compilador LaTeX → DOCX (`doctex`)

<p align="left">
  <img src="website/assets/logo-full.svg" alt="DocTeX" height="54" />
</p>

**[Site Oficial e Downloads](https://lsodias.github.io/DocTeX/)** • **[Releases (v0.1.0)](https://github.com/lsodias/DocTeX/releases)** • **[Discussões](https://github.com/lsodias/DocTeX/discussions)** • **[Reportar Bug / Fidelidade](https://github.com/lsodias/DocTeX/issues)**

Compilador **open-source, gratuito e multiplataforma (macOS, Windows e Linux)** de código-fonte **LaTeX (`.tex`) para Microsoft Word (`.docx`)** com fidelidade visual 1:1 para **artigos científicos e relatórios corporativos**.

> **Foco do projeto:** Compilar diretamente projetos `.tex` para `.docx` nativo — com equações **OMML** editáveis, numeração e referências cruzadas dinâmicas (`SEQ`/`Bookmark`/`REF`), bibliografia resolvida e gráficos vetoriais (`SVG + PNG`) — usando o motor TeX real como fonte de verdade (*ground truth*).

## Primeira conversão

O executável oficial da CLI é `doctex`. Use Git, Rust estável com Cargo, Pandoc **3.14**
e uma distribuição TeX com LuaLaTeX, BibTeX, dvisvgm, TikZ, standalone, cancel e
multirow. O diagnóstico `scripts/doctor.sh` usa `xmllint`. O Pandoc 3.1.3 perde rótulos de
equações em dois exemplos do projeto.

Após aceitar o convite do GitHub, faça o primeiro clone em uma pasta nova.

```sh
git clone https://github.com/lsodias/DocTeX.git
cd DocTeX/core
cargo run --locked --bin doctex -- doctor
cargo run --locked --bin doctex -- compile ../tests/fixtures/01-minimal/main.tex -o target/exemplo.docx
```

Abra `core/target/exemplo.docx` no Word. Para converter outro documento,
substitua o caminho do arquivo de entrada. Salve o resultado definitivo fora
de `target`, pois `cargo clean` remove essa pasta.

No macOS com Rustup instalado pelo Homebrew, se o terminal não localizar
o Cargo, execute `export PATH="$(brew --prefix rustup)/bin:/Library/TeX/texbin:$PATH"`.
No Linux, consulte as dependências e o instalador do Pandoc no
[fluxo de testes](.github/workflows/ci.yml). No Windows, adicione as ferramentas
ao PATH e use o PowerShell. O diagnóstico da CLI verifica LuaLaTeX, dvisvgm
e Pandoc. Para testar também o BibTeX e os arquivos XML, rode a suíte completa.

## TinyTeX e dependências ausentes

Sem LuaLaTeX instalado, consulte o [guia de instalação pessoal do TinyTeX](scripts/README.md#tinytex-pessoal). Confira a distribuição ativa e o gerenciador com `doctex doctor`. O DocTeX só solicita instalações de pacotes quando você autoriza a operação para uma compilação de um projeto confiável.

```sh
doctex compile main.tex -o main.docx --install-missing-packages
```

A opção consulta o CTAN e modifica a distribuição ativa por meio do `tlmgr`. Para MiKTeX, use o MiKTeX Console.

## Validação e automação

Em `core/`, use o comando `validate` para conferir a estrutura XML/OPC de um DOCX sem abrir o Word. O validador funciona sem TeX ou Pandoc. Para consumir o resultado em um script, acrescente `--json`.

```sh
cargo run --locked --bin doctex -- validate target/exemplo.docx
cargo run --locked --bin doctex -- validate target/exemplo.docx --json
cargo run --locked --bin doctex -- doctor --json
cargo run --locked --bin doctex -- compile ../tests/fixtures/01-minimal/main.tex -o target/exemplo.docx --report target/relatorio.json --report-schema v2 --json
```

Por padrão, `--report caminho.json` grava o array original de diagnósticos (v1). Para incluir métricas, tempos e validação OPC no arquivo, use `--report-schema v2`. A opção `--json` controla a saída padrão de forma independente. Cada execução produz um único objeto JSON com `command`, `ok` e `error`. Os códigos de saída são 0 para sucesso, 1 para falha e 2 para argumentos inválidos.

Consulte o [contrato da CLI](docs/ARCHITECTURE.md#contrato-json-da-cli) para interpretar os campos e os limites da validação.

## Desenvolvimento colaborativo

O protocolo completo da equipe e dos agentes (**Antigravity**, **Claude Code** e **Codex**)
está centralizado em [AGENTS.md](AGENTS.md) (importado automaticamente por [CLAUDE.md](CLAUDE.md)).

Antes de iniciar uma tarefa, verifique as [issues](https://github.com/lsodias/DocTeX/issues) e
os [pull requests abertos](https://github.com/lsodias/DocTeX/pulls), atribua a issue a si e
crie uma branch dedicada a partir da `main` atualizada (`<tipo>/<issue>-<slug>`):

```sh
git fetch origin
git switch main
git pull --ff-only origin main
git switch -c feat/12-melhoria-referencias
```

Em `core/`, execute `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`
e `cargo test --workspace --locked --no-fail-fast`. Revise `git status`, faça commits
descritivos em português, envie a branch com `git push -u origin HEAD` e abra um
[pull request](https://github.com/lsodias/DocTeX/compare) em rascunho preenchendo o template.
Aguarde os três resultados da [integração contínua](https://github.com/lsodias/DocTeX/actions)
e a revisão antes de integrar.
O Linux executa `rustfmt`, `clippy` e a suíte completa. Windows e macOS
verificam formatação e `clippy`, compilam todos os testes e executam os testes
de esquema, parsers de AUX/BBL/LOG, pré-processador, extrator gráfico e CLI.
Os três sistemas validam OMML e DOCX em Rust. A suíte usa `roxmltree` e dispensa `xmllint`.

## Documentação Principal

- [Visão Geral e Convite para Colaboração](docs/VISAO_GERAL_CONVITE.md) — Resumo executivo do estado atual, arquitetura, roadmap e proposta de interface (também disponível em [PDF](docs/apresentacao/doctex-convite.pdf) e [DOCX](docs/apresentacao/doctex-convite.docx)).
- [Arquitetura do Sistema](docs/ARCHITECTURE.md) — Pipeline híbrido, IR Canônica, Emissor OOXML e estratégia multiplataforma.
- [Roadmap por Fases](docs/ROADMAP.md) — Plano incremental (Fase 1: MVP, Fase 2: Fidelidade Editorial & Relatórios, Fase 3: Qualidade & Desktop).
- [ADR 0001 — Arquitetura Base](docs/adr/0001-core-architecture.md) — Justificativa da stack recomendada (Rust + Tauri v2) e alternativas avaliadas.
- [ADR 0002 — Sugestões Incorporáveis do WordCraft e Parâmetros](docs/adr/0002-wordcraft-integration-and-parameters.md) — Análise do `storytold/wordcraft`, frentes incorporáveis (validador OPC nativo, `wordcraft-cli` opcional) e matriz calibrada de parâmetros.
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
