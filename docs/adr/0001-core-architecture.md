# ADR 0001 — Arquitetura Base do DocTeX: Core em Rust + Desktop Tauri v2 + Pipeline TeX Híbrido

- **Status:** Aprovado e implementado nas Fases 1–2
- **Contexto:** Projeto **DocTeX** — compilador open-source, gratuito e multiplataforma (macOS, Windows, Linux), focado exclusivamente na compilação de código-fonte `.tex` para `.docx` (artigos científicos e relatórios corporativos).

## Decisão

1. **Separar o compilador (`core/`) da interface gráfica (`desktop/`):**
   - O motor é construído como um conjunto de bibliotecas modulares + CLI executável (`doctex`).
   - A interface gráfica apenas consome a biblioteca do motor, sem duplicar lógica de compilação.
2. **Usar Rust no `core/` e Tauri v2 no `desktop/`:**
   - Gera binários nativos sem exigir Python ou Node.js instalados no sistema do usuário.
   - Garante empacotamento leve e consistente em macOS, Windows e Linux.
   - Oferece tipagem estática forte para a IR Canônica e para a geração de XML OOXML/OMML, reduzindo drasticamente bugs de documentos corrompidos.
   - Facilita paralelismo nativo (ex.: compilação concorrente de gráficos TikZ) e integração futura com `latexml-oxide` (também em Rust).
3. **Pipeline Híbrido com IR Canônica (`schemas/ir-v1.schema.json`):**
   - Execução real do motor TeX (`LuaLaTeX` em modo isolado) como fonte de verdade para contadores (`.aux`), bibliografia (`.bbl`) e gráficos vetoriais (`dvisvgm`).
   - Frontends de parsing plugáveis (começando por Pandoc AST na Fase 1 e expandindo para LaTeXML / `latexml-oxide` / `luamml` na Fase 2).
   - Emissor OOXML próprio gerando equações OMML nativas, campos `SEQ`/`Bookmark`/`REF` e imagens `asvg:svgBlip` + PNG.
4. **Distribuição macOS fora da App Store:**
   - Evita as restrições do App Sandbox que conflitam com a execução de binários externos (`/Library/TeX/texbin`) e instalação sob demanda de pacotes via `tlmgr` (TinyTeX).

## Alternativas Consideradas

- **Python (`python-docx` + `lxml`) + UI Desktop:**
  - *Prós:* Prototipagem inicial muito rápida; grande familiaridade no meio acadêmico.
  - *Contras:* Empacotamento multiplataforma frágil (PyInstaller/Nuitka), binários grandes, falsos positivos de antivírus no Windows e necessidade de ponte IPC/subprocesso com a UI.
  - *Quando reconsiderar:* Se a equipe priorizar máxima velocidade de prototipagem em Python na Fase 1, o contrato [`schemas/ir-v1.schema.json`](../../schemas/ir-v1.schema.json) permite prototipar módulos em Python e migrar depois para Rust sem alterar o desenho do sistema.
- **TypeScript/Node (`dolanmiu/docx` + `fiduswriter/mathml2omml`) + Electron:**
  - *Prós:* Excelentes bibliotecas prontas para DOCX e MathML→OMML; única linguagem entre core e UI.
  - *Contras:* Alto consumo de memória e tamanho de instalador do Electron; menor ergonomia para manipulação de processos TeX e binários CLI distribuíveis.

## Consequências

- **Positivas:** Excelente desempenho, CLI de primeira classe para usuários técnicos/CI, app desktop leve para usuários finais, e base sólida para a Fase 2 e Fase 3.
- **Trade-offs:** Curva inicial um pouco maior na implementação do Emissor OOXML em Rust (em comparação a `python-docx` ou `dolanmiu/docx`), mitigada pelo foco estrito no subconjunto OOXML necessário e pela bateria de testes automatizados desde a Fase 1.
