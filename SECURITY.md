# Política de Segurança do DocTeX

O **DocTeX** processa arquivos `.tex`, `.bib`, imagens e templates `.docx` externos. A segurança no processamento de entradas não confiáveis é uma prioridade central do projeto.

## Salvaguardas Atuais

- **Compilação TeX isolada (`core/tex-runner` e `core/graphics`):** `LuaLaTeX` é executado com `--no-shell-escape`, `shell_escape=f`, `openout_any=p`, diretório temporário isolado e timeout rígido contra loops infinitos.
- **Guarda de inclusões (`core/frontend-tex`):** detecção de ciclos em `\input`/`\include` e prevenção contra recursão infinita em macros (`FE012`).
- **Emissão OOXML segura (`core/ooxml-emitter`):** escape XML rigoroso e validação estrutural das partes do pacote OPC (hardening adicional de `--template` contra ZIP slip/bomb e XXE rastreado na Issue #12).

## Como Reportar uma Vulnerabilidade

**Não abra uma Issue pública** para vulnerabilidades de segurança ativas (como execução arbitrária de comandos, leitura indevida de arquivos, ZIP slip/bomb ou XXE).

Reporte de forma privada:
1. Utilize o recurso **Security Advisories** do GitHub no repositório `lsodias/DocTeX` (*Security → Advisories → Report a vulnerability*), ou
2. Entre em contato diretamente com o mantenedor (`@lsodias`) informando:
   - Descrição do problema e impacto potencial;
   - Arquivo `.tex` ou `.docx` mínimo para reprodução;
   - Sistema operacional e versão do `tex2docx`.

Responderemos com confirmação de recebimento e plano de correção coordenada.
