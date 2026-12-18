# `desktop/` — Interface Gráfica Multiplataforma do DocTeX (Tauri v2)

Aplicativo desktop **DocTeX**, gratuito e open-source para **macOS, Windows e Linux**, construído sobre **Tauri v2** consumindo diretamente os crates Rust de `core/` (sem duplicar lógica de compilação e sem exigir Node.js no build).

Consulte o [ADR 0004](../docs/adr/0004-desktop-architecture-and-preview.md) para os detalhes arquiteturais, decisões de segurança IPC e a estratégia progressiva de pré-visualização.

## Funcionalidades Implementadas (Etapa 3.2 — Issue #15)
- **Drag-and-drop** de arquivos `.tex` ou pastas completas de projeto (detecção automática de `main.tex` / `\documentclass` e seleção entre múltiplos candidatos).
- **Seletor de modo e template:** Fiel ao PDF 1:1, Padrão Acadêmico, ABNT, IEEE, Relatório Corporativo ou `--template` externo (`.docx`), além de controle de motor TeX (`LuaLaTeX`), instalação opt-in de pacotes CTAN faltantes e exportação do relatório `--report-schema v2`.
- **Progresso por estágio em tempo real:** Preparação → Motor TeX/Gráficos/Frontend → Emissor OOXML/OMML → Validação OPC Tier 0, com métricas v2 e selo de integridade.
- **Painel de Diagnósticos clicável:** filtros por severidade, sugestões acionáveis e visor contextual de código-fonte `.tex` destacando a linha exata.
- **Pré-visualização Nível A (ADR 0004):** abertura com 1 clique do `.docx` gerado, do `.pdf` irmão de referência (quando presente) e da pasta de saída.
- **Assistente de Ambiente:** detecção ao vivo de `lualatex`, distribuição TeX, `tlmgr`, `dvisvgm`, `pandoc`, `kpsewhich`, instalação em 1 clique das fontes Computer Modern Unicode (CMU) e consulta/instalação assistida do TinyTeX-1 (`scripts/setup_tinytex.py`).

## Pré-requisitos de Desenvolvimento
- **Rust estável** (`edition = 2024`).
- **macOS:** Xcode Command Line Tools (WKWebView nativo).
- **Windows:** MSVC Build Tools (WebView2 nativo).
- **Linux (Ubuntu/Debian):** bibliotecas GTK3 e WebKit2GTK:
  ```bash
  sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev
  ```

## Execução e Testes Locais

A partir de `desktop/src-tauri/`:

```bash
# Formatação e lint estrito
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings

# Testes automatizados da camada de serviço e integração
cargo test --locked --no-fail-fast

# Executar o aplicativo desktop em modo de desenvolvimento
cargo run --locked
```

> O empacotamento final de instaladores (`.dmg`, `.msi`/`.exe`, `.AppImage`/`.deb`) é tratado na **Etapa 3.3 (Issue #16)**.
