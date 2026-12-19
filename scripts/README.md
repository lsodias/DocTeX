# `scripts/` — Automação, Setup e Empacotamento do DocTeX

Scripts multiplataforma de suporte ao desenvolvimento e release do **DocTeX**:

- **Fase 1:** verificação de ambiente (`lualatex`, `dvisvgm`, `pandoc`, `rustc`) e instalação opcional do **TinyTeX**.
- **Fase 2:** sincronização de pacotes CTAN mínimos para o TinyTeX embutido e geração dos templates `.docx`.
- **Fase 3:** empacotamento e assinatura/notarização para macOS (`.dmg`), Windows (`.msi`/`.exe`) e Linux (`.AppImage`/`.deb`).

## TinyTeX pessoal

Use Python 3.12 ou superior para instalar o pacote [TinyTeX-1 v2026.12.04](https://github.com/rstudio/tinytex-releases/releases/tag/v2026.12.04). O script usa a biblioteca padrão. Na raiz do repositório, confira o plano antes de instalar.

```sh
python3 scripts/setup_tinytex.py --dry-run
python3 scripts/setup_tinytex.py
```

No Windows, substitua `python3` por `py -3`. O plano mostra a URL, o SHA-256 esperado e o destino. O modo `--dry-run` dispensa rede. A instalação exige acesso ao GitHub e não pede elevação de privilégios. Não execute como administrador.

| Sistema | Pasta pessoal | Binários |
| --- | --- | --- |
| macOS Intel e Apple Silicon | `~/Library/TinyTeX` | `bin/universal-darwin` |
| Linux x86_64 e arm64 | `~/.TinyTeX` | `bin/x86_64-linux` ou `bin/aarch64-linux` |
| Linux musl x86_64 | `~/.TinyTeX` | `bin/x86_64-linuxmusl` |
| Windows | `%APPDATA%\\TinyTeX` | `bin\\windows` |

O script aceita apenas os artefatos fixados no código. Ele verifica o SHA-256 antes de extrair o TAR com filtro de dados ou iniciar o arquivo autoextraível oficial do Windows com `-y`. A extração ocorre em diretório temporário. O instalador verifica a presença de LuaLaTeX e recusa substituir uma instalação existente. Para atualizar os hashes, confira os nomes e o campo `digest` dos [artefatos oficiais da versão](https://api.github.com/repos/rstudio/tinytex-releases/releases/tags/v2026.12.04).

Confira `doctex doctor --json`. O script preserva o PATH global. Se houver outra distribuição ativa ou alguma ferramenta auxiliar não encontrar o TeX, coloque a pasta de binários do TinyTeX no início do PATH da sessão. Pandoc continua sendo instalado separadamente. A instalação de pacotes precisa de uma versão do TeX Live compatível com o repositório CTAN ativo.

### Dependências ausentes

```sh
doctex compile main.tex -o main.docx --install-missing-packages
```

Use a opção apenas com projetos confiáveis. Um documento pode produzir mensagens no log. A opção permite acesso à rede e alterações na distribuição ativa, inclusive dependências transitivas. O DocTeX não executa `sudo`, não atualiza o gerenciador e não troca de distribuição se a instalação falhar. Para MiKTeX, use o MiKTeX Console. Em instalações de sistema sem permissão de escrita, prefira o TinyTeX pessoal.

O runner aceita erros de arquivo ausente do LaTeX com extensão `.sty` ou `.cls`. Consulta o provedor no CTAN com `tlmgr search --global --file`, instala somente se houver um único provedor válido e repete a compilação em diretório limpo. A opção é incompatível com `--no-tex`. Sem a opção, o DocTeX apenas sugere a instalação. As políticas próprias do motor TeX continuam valendo.

### Empacotamento da CLI (`scripts/package_cli.py`)

Empacota o binário `doctex`, templates `.docx`, `README.md` e `scripts/setup_tinytex.py` em `.tar.gz` (macOS/Linux) ou `.zip` (Windows) e gera `SHA256SUMS.txt`. Consulte [`docs/RELEASE.md`](../docs/RELEASE.md) para o fluxo completo do workflow `.github/workflows/release.yml`.

### Relatório diário por e-mail (`scripts/daily_report.py`)

O workflow [`.github/workflows/daily-report.yml`](../.github/workflows/daily-report.yml) executa diariamente às **23:00 BRT** (`02:00 UTC`) para consolidar downloads por plataforma, novas Issues/Discussions/PRs das últimas 24h, estrelas e forks, enviando o relatório via SMTP TLS (portas `465` ou `587`). Configure em **Settings → Secrets and variables → Actions**:
- `SMTP_USER` (ex.: sua conta Gmail)
- `SMTP_PASS` (Senha de App de 16 dígitos)
- `REPORT_EMAIL_TO` (e-mail de destino)
- Opcionais: `SMTP_HOST` (padrão `smtp.gmail.com`), `SMTP_PORT` (padrão `465`) e `METRICS_TOKEN` (PAT com leitura de `Administration` para incluir tráfego de 14 dias).

### Testes sem rede

```sh
python3 -B scripts/test_setup_tinytex.py
python3 -B scripts/test_package_cli.py
python3 -B scripts/test_daily_report.py
cd core
cargo test --locked -p tex2docx-tex-runner --lib --test package_recovery
cargo test --locked -p tex2docx-cli --test json_cli
```

O teste de recuperação compila um simulador local com `rustc` e usa uma pasta temporária exclusiva para o motor e o gerenciador.
