# `scripts/` — Automação, Setup e Empacotamento do DocTeX

Scripts multiplataforma de suporte ao desenvolvimento e release do **DocTeX**:

- **Fase 1:** verificação de ambiente (`lualatex`, `dvisvgm`, `pandoc`, `rustc`) e instalação opcional do **TinyTeX**.
- **Fase 2:** sincronização de pacotes CTAN mínimos para o TinyTeX embutido e geração dos templates `.docx`.
- **Fase 3:** empacotamento e assinatura/notarização para macOS (`.dmg`), Windows (`.msi`/`.exe`) e Linux (`.AppImage`/`.deb`).
