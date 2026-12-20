# ADR 0004 — Arquitetura do Aplicativo Desktop (Tauri v2) e Estratégia de Pré-visualização

- **Status:** Aprovado e implementado na Etapa 3.2 (Issue #15)
- **Data:** 2026-12-18
- **Contexto:** O [Roadmap (Fase 3)](../ROADMAP.md) e a [Issue #15](https://github.com/lsodias/DocTeX/issues/15) estabelecem a entrega do aplicativo desktop multiplataforma em `desktop/` sobre **Tauri v2**, consumindo diretamente a biblioteca Rust do `core/` sem duplicar lógica de compilação, além da definição explícita da estratégia de pré-visualização antes de acoplar dependências externas de preview.

---

## 1. Decisões Arquiteturais

### 1.1 Backend Rust nativo consumindo `core/` diretamente
- O pacote `desktop/src-tauri/` mantém seu próprio `Cargo.toml` e `Cargo.lock` (workspace isolado) para não poluir o grafo de dependências da CLI (`core/Cargo.toml`), referenciando diretamente os crates locais do motor via `path`:
  - `tex2docx-ir` (IR canônica, diagnósticos e `SourceSpan`);
  - `tex2docx-tex-runner` (descoberta de `lualatex`, distribuição TeX, `tlmgr`, `kpsewhich` e recuperação opcional de pacotes CTAN);
  - `tex2docx-frontend-tex` (pipeline TeX + gráficos + frontend → IR);
  - `tex2docx-ooxml-emitter` (emissão `.docx`, perfis `StyleProfile`, `--template` e validador OPC Tier 0);
  - `tex2docx-cli` (biblioteca interna compartilhada `report`, `font_fix` e `fonts` para métricas `--report-schema v2` e instalação/normalização de fontes CMU).
- Toda a lógica de negócio desktop (resolução de projeto a partir de arquivo ou pasta, execução do pipeline com callbacks de progresso, inspeção contextual de trechos `.tex`, diagnósticos acionáveis e checagem de ambiente) vive em módulos Rust puros (`service/`, desacoplados do WebView), permitindo cobertura completa de testes determinísticos via `cargo test` em macOS, Linux e Windows.

### 1.2 Frontend WebView zero-bundler (HTML5 + CSS3 + ES Modules)
- A interface gráfica em `desktop/ui/` utiliza **HTML5 semântico, CSS moderno e ES Modules nativos**, comunicando-se com o backend Rust via `window.__TAURI__` (`withGlobalTauri: true`) e capabilities restritas em `desktop/src-tauri/capabilities/default.json`.
- **Motivação:**
  - Elimina a dependência de Node.js, `npm` ou `node_modules` para compilar, testar e manter o aplicativo nos três sistemas operacionais e no CI.
  - Mantém o binário final leve, audível e alinhado ao princípio do [ADR 0001](0001-core-architecture.md) (binário nativo sem runtimes pesados).
  - Permite evolução futura para bundler/TypeScript apenas se a complexidade visual justificar o custo adicional.

### 1.3 Progresso por estágio e Diagnósticos Clicáveis
- A compilação roda fora da thread principal da UI (`tauri::async_runtime::spawn_blocking`) e emite eventos estruturados `doctex://compile-progress` para cada estágio do pipeline:
  1. `preparing` — Resolução do arquivo `.tex` raiz e validação de opções/template;
  2. `frontend` — Motor TeX (LuaLaTeX / `.aux` / `.bbl`), externalização vetorial de gráficos e frontend → IR;
  3. `emission` — Emissão OOXML e equações OMML nativas → `.docx`;
  4. `validation` — Validação nativa XML/OPC Tier 0 (`validate_docx`).
- Cada diagnóstico retornado no envelope `report-schema v2` é enriquecido com uma **sugestão acionável** e, quando possui `SourceSpan` (`file`/`line`/`column`), permite ao usuário clicar no item para abrir o **inspetor contextual de código `.tex`** na linha exata (com margem de linhas vizinhas) ou abrir o arquivo no editor padrão do sistema.

### 1.4 Assistente de Ambiente e Segurança
- **Diagnóstico ao vivo:** consulta diretamente `find_lualatex`, `distribution`, `find_tlmgr`, `find_tex_binary("dvisvgm")`, `find_tex_binary("kpsewhich")`, `find_pandoc` e verifica as 13 fontes Computer Modern Unicode + `Latin Modern Math` no diretório de fontes do usuário.
- **Fontes CMU com 1 clique:** executa a mesma rotina da CLI (`tex2docx install-fonts`), aplicando a normalização OpenType (`OS/2` e `nameID 2`) para compatibilidade plena com o Microsoft Word.
- **Bootstrap TinyTeX assistido:** consulta primeiro o plano verificado (`scripts/setup_tinytex.py --dry-run`, exibindo URL oficial, SHA-256 fixado e diretório pessoal) e só executa a instalação após ação explícita do usuário, sem `sudo` e sem sobrescrever distribuições existentes.
- **Segurança IPC:** Content Security Policy (CSP) explícita (`default-src 'self'`), permissões Tauri limitadas aos comandos internos do DocTeX e diálogos nativos de arquivo, sem acesso arbitrário a shell.

---

## 2. Estratégia de Pré-visualização (Preview)

Para evitar acoplar dependências externas pesadas ou frágeis (como embutir LibreOffice, Chromium extra ou conversores proprietários no instalador), o DocTeX adota uma estratégia de pré-visualização em **3 níveis progressivos**:

| Nível | Alvo | Mecanismo | Dependências extras no instalador |
| --- | --- | --- | --- |
| **Nível A (v1.0 — implementado)** | Entrega imediata e confiável | **Abertura nativa com 1 clique** do `.docx` gerado (Word / LibreOffice / Pages) e do `.pdf` de referência (quando presente junto ao projeto), somada ao **Painel de Inspeção Estrutural** (métricas v2, selo OPC Tier 0, tempos por estágio e visor clicável de trechos `.tex`). | **Zero** |
| **Nível B (v1.1 — opcional)** | Conferência visual lado a lado dentro do app | Visualizador PDF integrado (ex.: PDF.js local) comparando o `.pdf` compilado pelo LuaLaTeX com um `.pdf` renderizado do `.docx` **apenas quando** LibreOffice headless estiver disponível no sistema do usuário (detecção opt-in, degradação limpa para o Nível A). | Opcional no ambiente do usuário |
| **Nível C (futuro)** | Auditoria visual semiautomática | Diff visual por página (sobreposição / destaque de diferenças) reutilizando a infraestrutura da bateria de regressão (`tests/corpus/`). | Opcional / modo desenvolvedor |

### Por que não acoplar renderizador DOCX embutido agora?
1. Renderizadores web de `.docx` em JavaScript (`docx-preview`, `mammoth`, etc.) **não implementam** fielmente OMML, campos dinâmicos `SEQ`/`REF`/`TOC`, `asvg:svgBlip`, cabeçalhos `fancyhdr` nem métricas de paginação do Word — o que geraria falsos alertas de fidelidade e confundiria o usuário.
2. Embutir LibreOffice elevaria o instalador de ~15 MB para >300 MB por plataforma.
3. O Nível A garante verificação real no aplicativo de destino (Microsoft Word / LibreOffice) com fidelidade 100% autêntica, enquanto o Nível B permanece desacoplado e pronto para ativação incremental sem alterar a arquitetura IPC.

---

## 3. Alternativas Consideradas

- **Chamar o binário `tex2docx` como sidecar/subprocesso a partir do Tauri:**
  - *Contras:* exige empacotar dois binários redundantes, dificulta emissão de eventos granulares em tempo real e duplica gestão de erros.
  - *Decisão:* descartado em favor da ligação direta aos crates Rust do `core/`, conforme [ADR 0001](0001-core-architecture.md).
- **Frontend em React/Vite + TypeScript:**
  - *Prós:* ecossistema amplo de componentes.
  - *Contras:* introduz toolchain Node.js/npm no CI multiplataforma e manutenção de dependências JS.
  - *Decisão:* adiado; a UI zero-bundler cobre com limpeza e performance superior todo o escopo da v1.0.

---

## 4. Consequências

- **Positivas:** build 100% Rust nos 3 SOs, zero duplicação entre CLI e Desktop, testes determinísticos sem necessidade de servidor gráfico para a camada de serviço, e contrato de preview transparente e seguro.
- **Trade-offs:** no Linux, a compilação do binário final Tauri requer bibliotecas de desenvolvimento GTK3 / WebKit2GTK (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`), documentadas em `desktop/README.md` e configuradas no CI.
