# Continuidade do DocTeX

Comunique-se em português brasileiro. Preserve o histórico e o compilador existente.
O GitHub privado `lsodias/DocTeX` é a referência central. Mantenha-o privado até
decisão expressa do proprietário. Nunca publique credenciais ou dados pessoais.

## Antes de desenvolver

1. Confira `pwd`, `git rev-parse --show-toplevel`, `git remote -v` e `git status -sb`.
   Neste Mac, use o checkout em OneDrive-Pessoal/Desenvolvimento/DocTeX.
   Não use a antiga cópia do HD externo. Evite edições simultâneas do mesmo
   checkout em máquinas sincronizadas pelo OneDrive.
2. Execute `git fetch origin`, confira `git branch -avv`, `gh pr list` e
   `git log --left-right --oneline main...origin/main`. Identifique mudanças de
   Matheus (HeliosMatt) e dos demais colaboradores, inclusive em branches abertas.
3. Preserve edições locais e commits não publicados. Com árvore limpa e sem
   divergência ou commits exclusivos na main local, execute `git switch main`
   e `git pull --ff-only origin main`. Se houver conflito, investigue antes de
   prosseguir. Nunca sobrescreva silenciosamente o trabalho de Matheus.
4. Crie uma branch por tarefa com `git switch -c codex/<tarefa>` a partir da
   main atualizada. Para retomar uma tarefa, confira a branch existente.
   Não desenvolva diretamente na main.

## Durante o trabalho

- Consulte README.md, docs/ARCHITECTURE.md, docs/ROADMAP.md e docs/adr/.
  Separe planos de recursos já validados. Preserve a IR versionada em
  schemas/ir-v1.schema.json e o isolamento entre frontend, motor TeX,
  gráficos, matemática, emissor OOXML e CLI. O executável atual é `tex2docx`.
- Preserve funcionalidades e compatibilidade com macOS, Windows e Linux.
  Mantenha módulos coesos, adicione testes para funcionalidades e regressões
  e atualize a documentação técnica afetada.
- Evite caminhos absolutos e dependências de uma máquina no código compartilhado.
  Neste checkout, mantenha `build.target-dir` fora do OneDrive no arquivo local
  ignorado `.cargo/config.toml`. Confira `target_directory` com
  `cargo metadata --locked --no-deps --format-version 1` em core antes de compilar.
  Não versione caches, saídas temporárias nem configurações pessoais.
- Sem autorização expressa, nunca faça force push, reset destrutivo ou
  exclusão de arquivos importantes.

## Validação e entrega

1. Revise `git status`, `git diff` e `git diff --check`. Execute os testes
   relevantes e, quando aplicável, a suíte completa em core com
   `cargo test --workspace --locked --no-fail-fast`. Confira também
   `cargo fmt --all -- --check` e `cargo clippy --workspace --all-targets --locked`.
2. Para validar o ambiente, execute `bash scripts/doctor.sh` na raiz em macOS
   ou Linux e `cargo run --locked --bin tex2docx -- doctor` em core.
   Valide os DOCX gerados em diretório temporário, incluindo integridade ZIP,
   XML, relacionamentos, campos e mídia aplicáveis. Para mudanças de layout,
   compare com os PDFs e confira abertura e atualização de campos no Word.
   Relate verificações que não puder executar.
3. Adicione somente os arquivos da tarefa. Confira `git diff --cached`,
   crie commits descritivos em português e publique com `git push -u origin HEAD`.
   Abra um pull request em rascunho para main com resumo e testes.
4. Acompanhe o GitHub Actions até a conclusão nos três sistemas. Corrija
   falhas introduzidas pela tarefa e repita a validação. Informe resultados,
   limitações e link do PR. Aguarde autorização explícita do proprietário
   para integrar à main.
