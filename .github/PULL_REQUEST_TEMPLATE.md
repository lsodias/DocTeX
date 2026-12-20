## Resumo

<!-- Descreva objetivamente o que mudou e por quê. -->

- **Issue vinculada:** #
- **Trilha:** <!-- ex.: trilha:editorial | trilha:qa-opc | trilha:tex-corpus | trilha:desktop -->
- **Crates / áreas afetadas:** <!-- ex.: core/frontend-tex, core/ooxml-emitter, docs/ -->

## Impacto em contratos e hotspots

- [ ] Sem alteração em `schemas/ir-v1.schema.json` (ou alteração aditiva e retrocompatível validada)
- [ ] Sem nova dependência em `core/Cargo.toml` ou `desktop/src-tauri/Cargo.toml` (ou dependência justificada abaixo)
- [ ] Sem arquivos temporários, caches ou caminhos locais de máquina incluídos

## Validação executada

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings`
- [ ] `cargo test --workspace --locked --no-fail-fast` em `core/` (e em `desktop/src-tauri/` quando alterar o Desktop)
- [ ] Validação de integridade OPC Tier 0 dos `.docx` gerados (`doctex validate`, quando aplicável)
- [ ] Site oficial (`website/` — PT-BR e EN) atualizado para refletir alterações, novidades ou Issue concluída (ou confirmado sem impacto visível)
- [ ] GitHub Actions aprovado em `ubuntu-24.04`, `macos-latest` e `windows-latest`

<!-- Informe aqui a contagem de testes e o sistema operacional usado na validação local. -->

## Limitações conhecidas / verificações não executadas

<!-- Liste explicitamente limitações, pendências ou verificações manuais (ex.: abertura/F9 no Microsoft Word). -->
