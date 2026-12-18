# Instruções para o Claude Code no DocTeX

Siga integralmente o protocolo permanente compartilhado da equipe:

@AGENTS.md

## Notas rápidas específicas para sessões do Claude Code

- Antes de propor ou editar código, consulte `gh issue list --state open`, `gh pr list --state open` e `git branch -avv` para evitar conflito com tarefas em andamento no Antigravity e no Codex.
- Não use o prefixo `codex/` em novas branches: adote `<tipo>/<issue>-<slug>` (ex.: `feat/14-opc-validator`, `fix/18-template-zip`, `docs/6-adr-wordcraft`).
- Antes de abrir ou atualizar um PR, rode em `core/`: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` e os testes do workspace.
- Mantenha alterações em `schemas/ir-v1.schema.json`, `core/Cargo.toml` e `core/ooxml-emitter/src/document_xml.rs` estritamente alinhadas à Issue e sinalizadas no PR.
