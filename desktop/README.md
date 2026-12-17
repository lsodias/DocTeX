# `desktop/` — Interface Gráfica Multiplataforma do DocTeX (Fase 3)

Aplicativo desktop **DocTeX**, gratuito e open-source para **macOS, Windows e Linux**, planejado sobre **Tauri v2**, consumindo diretamente a biblioteca de compilação em `core/`.

## Funcionalidades Planejadas (Fase 3)
- Arrastar e soltar arquivos `.tex` ou pastas completas de projeto.
- Seleção de template `.docx` (`templates/`) e modo de compilação.
- Progresso visual por etapa (TeX Runner → Gráficos → Frontend → Emissor OOXML).
- **Painel de Diagnóstico:** avisos de pacotes não mapeados, macros desconhecidas ou degradações OMML com arquivo e linha de origem.
- Assistente de configuração do motor TeX (detecta MacTeX/TeX Live/MiKTeX ou instala TinyTeX sob demanda).
