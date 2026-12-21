const REPO = "lsodias/DocTeX";
const FALLBACK_VERSION = "v0.1.1";

const STRINGS = {
  pt: {
    "nav.features": "Recursos",
    "nav.arch": "Arquitetura",
    "nav.how": "Como funciona",
    "nav.download": "Download",
    "nav.guide": "Como testar",
    "nav.roadmap": "Roadmap",
    "nav.community": "Comunidade",
    "hero.badge": "Open-Source MIT • Tudo-em-Um (Zero Dependências)",
    "hero.title": "Do LaTeX ao Word nativo — sem quebrar equações, referências nem layout.",
    "hero.subtitle":
      'O <strong>DocTeX</strong> é um compilador gratuito e multiplataforma que usa o próprio <code>LuaLaTeX</code> como fonte de verdade para gerar documentos <code>.docx</code> editáveis com fidelidade visual 1:1 ao PDF.',
    "hero.allDownloads": "Todas as plataformas & CLI",
    "hero.micro":
      "Gratuito para sempre • macOS universal (.dmg), Windows (.exe/.msi), Linux (.deb/.AppImage) e CLI <code>doctex</code>.",
    "features.eyebrow": "Projetado para fidelidade real",
    "features.title": "Resolve os “últimos 10%” que conversores genéricos quebram",
    "features.subtitle":
      "Ideal para artigos científicos, dissertações, teses e relatórios técnicos corporativos revisados no Microsoft Word.",
    "f1.title": "Equações OMML 100% editáveis",
    "f1.desc":
      "Tradutor nativo em Rust para equações inline e display (<code>equation</code>, <code>align</code>, <code>gather</code>, <code>cases</code>, matrizes) editáveis no editor oficial do Word.",
    "f2.title": "Numeração dinâmica SEQ, REF e TOC",
    "f2.desc":
      "Usa o <code>.aux</code> oficial do LuaLaTeX para pré-calcular contadores (abertura limpa sem alertas no Word) mantendo campos dinâmicos atualizáveis com <code>F9</code>.",
    "f3.title": "TikZ, PGFPlots e PDFs vetoriais",
    "f3.desc":
      "Externalização paralela para SVG (<code>dvisvgm --no-fonts</code> / <code>pdftocairo</code>) embutido como <code>asvg:svgBlip</code> com fallback PNG 2× automático.",
    "f4.title": "Fidelidade 1:1 + Perfis ABNT & IEEE",
    "f4.desc":
      "Espelha margens, recuos, <code>CMU Serif</code>, <code>xcolor</code>, <code>longtable</code>, <code>fancyhdr</code> e <code>tcolorbox</code> — ou aplica perfis ABNT, IEEE, Corporativo e <code>--template</code>.",
    "f5.title": "App Desktop Tauri v2 leve",
    "f5.desc":
      "Arraste arquivos <code>.tex</code> ou pastas de projeto, acompanhe o progresso por estágio, clique nos diagnósticos para abrir a linha exata e instale TinyTeX e fontes CMU com 1 clique.",
    "f6.title": "Validador OPC nativo & CLI",
    "f6.desc":
      "Todo <code>.docx</code> passa por validação XML/OPC Tier 0 (zero avisos de reparo no Word). A CLI <code>doctex</code> oferece <code>validate</code>, <code>--report-schema v2</code> e <code>--json</code> para CI.",
    "how.eyebrow": "Arquitetura Híbrida",
    "how.title": "Por que o DocTeX mantém fidelidade 1:1 ao PDF?",
    "how.subtitle":
      "Em vez de adivinhar o layout do LaTeX, o DocTeX consulta o motor TeX real em ambiente isolado e emite OOXML limpo.",
    "s1.title": "Motor TeX Isolado",
    "s1.desc":
      "Executa <code>LuaLaTeX</code> (<code>--no-shell-escape</code>) e <code>BibTeX</code> em diretório temporário para extrair geometria real, <code>.aux</code> e <code>.bbl</code>.",
    "s2.title": "Gráficos & IR Canônica v1",
    "s2.desc":
      "Expande macros personalizadas, externaliza <code>TikZ</code>/<code>PGFPlots</code> em paralelo e valida o documento no contrato JSON Schema <code>ir-v1</code>.",
    "s3.title": "OMML & Emissor OOXML",
    "s3.desc":
      "Gera <code>word/document.xml</code> modular por família textual, equações OMML nativas, cabeçalhos <code>fancyhdr</code> e campos <code>SEQ</code>/<code>REF</code>/<code>TOC</code>.",
    "s4.title": "Validação OPC Tier 0",
    "s4.desc":
      "Audita integridade ZIP, XML sem DTD, relacionamentos internos e IDs únicos antes de entregar o <code>.docx</code> pronto para o Word.",
    "arch.eyebrow": "Estratégia & Engenharia Aberta",
    "arch.title": "Como resolvemos a conversão LaTeX → DOCX",
    "arch.subtitle":
      "LaTeX é uma linguagem Turing-completa orientada a macros e caixas; Word (OOXML) é um formato declarativo em XML/ZIP. Entenda por que adotamos um compilador híbrido modular.",
    "arch.c1.tag": "Abordagem 1 • Limitada",
    "arch.c1.title": "Conversores puramente simbólicos",
    "arch.c1.desc":
      "Tentam interpretar o <code>.tex</code> sem rodar o motor TeX. Resultado: contadores errados, macros ignoradas, diagramas <code>TikZ</code> perdidos e margens genéricas.",
    "arch.c2.tag": "Abordagem 2 • Ineditável",
    "arch.c2.title": "Conversão a partir do PDF",
    "arch.c2.desc":
      "Copia a aparência visual, mas destrói a semântica: cria caixas de texto soltas, transforma equações em imagens/texto quebrado e elimina campos dinâmicos <code>SEQ</code>/<code>REF</code>.",
    "arch.c3.tag": "Estratégia DocTeX • Híbrida",
    "arch.c3.title": "Motor TeX Real + IR v1 + Emissor OOXML",
    "arch.c3.desc":
      "Usa o <code>LuaLaTeX</code> real em sandbox como oráculo de geometria, <code>.aux</code> e <code>.bbl</code>, desacopla frontends via <strong>IR Canônica v1</strong> e emite <strong>OMML + OOXML nativos</strong> validados no Tier 0.",
    "arch.topoTitle": "Topologia Modular: 7 Crates Rust + App Desktop Tauri v2",
    "arch.topoSub":
      "Cada família de elementos textuais (<code>M01–M29</code>, ADR 0003) vive em submódulos espelhados em <code>elements/</code>, permitindo contribuições paralelas sem conflitos.",
    "arch.docMd": "ARCHITECTURE.md ↗",
    "arch.docPdf": "PDF Técnico ↗",
    "arch.cr1": "IR Canônica v1, bookmarks determinísticos e validação JSON Schema.",
    "arch.cr2": "LuaLaTeX/BibTeX isolados, sonda de layout, parsers <code>.aux</code>/<code>.bbl</code>/<code>.log</code> e TinyTeX/CTAN.",
    "arch.cr3": "Externalização paralela de TikZ, PGFPlots e <code>.pdf</code>/<code>.eps</code> → SVG + PNG 2×.",
    "arch.cr4": "Pré-processador, expansor de macros, <code>trait TexFrontend</code> plugável e módulos <code>elements/</code>.",
    "arch.cr5": "Compilador nativo LaTeX Math → OMML (<code>m:oMath</code> / <code>m:oMathPara</code>) para o Word.",
    "arch.cr6": "Emissor modular OOXML, perfis 1:1/ABNT/IEEE, <code>--template</code> seguro e validador OPC Tier 0.",
    "arch.cr7": "Executável <code>doctex</code>, relatório v2 (<code>--json</code>) e normalizador OpenType de fontes CMU.",
    "arch.cr8": "UI multiplataforma consumindo <code>core/*</code> direto, diagnósticos clicáveis e runtime Tudo-em-Um offline (Pandoc + TinyTeX + CMU).",
    "arch.adrsLabel": "Decisões registradas (ADRs):",
    "arch.sugEyebrow": "Espaço Aberto para Sugestões",
    "arch.sugTitle": "Tem ideias para melhorar nossa arquitetura ou estratégia de conversão?",
    "arch.sugDesc":
      "Queremos ouvir especialistas em TeX/LaTeX, desenvolvedores Rust, pesquisadores e revisores Word. Proponha novos frontends (como <code>LaTeXML</code> ou <code>luamml</code>), melhorias na IR v1, otimizações de fidelidade 1:1 ou novos módulos textuais!",
    "arch.sugBtnArch": "Sugerir melhoria de arquitetura →",
    "arch.sugBtnStrat": "Propor melhoria de conversão",
    "arch.sugBtnMod": "Propor novo módulo LaTeX",
    "dl.eyebrow": "Download Oficial",
    "dl.title": "Baixe o DocTeX gratuitamente",
    "dl.recommended": "Recomendado",
    "dl.macosDesc": "Apple Silicon (M1–M4) e Intel • macOS 11+ • Tudo-em-Um (Pandoc + TinyTeX + CMU)",
    "dl.macosCli": "Binário universal + templates ABNT/IEEE + TinyTeX • 3,5 MB",
    "dl.macosHint":
      "<strong>Primeira abertura (sem certificado pago):</strong> clique com o botão direito em <code>DocTeX.app</code> → <strong>Abrir</strong> (ou permita em <em>Ajustes do Sistema → Privacidade e Segurança</em>).",
    "dl.winExe": "Instalador Tudo-em-Um (sem exigir admin • Pandoc + TinyTeX + CMU embutidos)",
    "dl.winOther": "Pacote corporativo Windows Installer (.msi) ou binário <code>doctex.exe</code>",
    "dl.winHint":
      "<strong>SmartScreen (sem certificado pago):</strong> na primeira execução, clique em <strong>Mais informações</strong> → <strong>Executar assim mesmo</strong>.",
    "dl.linuxDeb": "Ubuntu 24.04 / Debian x86_64 • Tudo-em-Um (Pandoc + TinyTeX + CMU)",
    "dl.linuxOther": "AppImage Tudo-em-Um para qualquer distro Linux ou CLI <code>doctex</code>",
    "dl.cliIntro":
      "Use a CLI <code>doctex</code> no terminal ou em pipelines de CI/CD para compilar e validar documentos automaticamente:",
    "dl.copy": "Copiar comandos",
    "dl.copied": "Copiado!",
    "dl.prereq":
      '<strong>Instalador Tudo-em-Um (Zero dependências):</strong> o App Desktop já embute <strong>Pandoc 3.15</strong>, <strong>TinyTeX</strong> (com <code>LuaLaTeX</code>, <code>TikZ</code>, <code>tcolorbox</code>, <code>biber</code>) e as <strong>13 fontes CMU</strong> — extração offline automática na 1ª abertura! <em>(Para usar apenas a CLI avulsa, instale Pandoc + TeX.)</em>',
    "guide.eyebrow": "Guia Prático • 2 minutos",
    "guide.title": "Passo a passo: como testar o DocTeX",
    "guide.subtitle":
      "Assista ao tour rápido em vídeo, baixe o arquivo <code>.tex</code> de exemplo e valide a fidelidade 1:1 do <code>.docx</code> diretamente no Microsoft Word.",
    "guide.kitTag": "Kit de Teste Oficial",
    "guide.kitTitle": "Teste agora com um .tex pronto",
    "guide.kitDesc":
      "Não precisa preparar um projeto seu logo de início: baixe o arquivo oficial já testado para conferir equações, referências, tabela e caixa de destaque no Word.",
    "guide.kit1": "Equação numerada editável em <code>OMML</code>",
    "guide.kit2": "Referências cruzadas <code>SEQ</code> / <code>REF</code> atualizáveis com <code>F9</code>",
    "guide.kit3": "Tabela <code>booktabs</code> com sombreamento <code>xcolor</code>",
    "guide.kit4": "Caixa de destaque <code>tcolorbox</code> (módulo M13)",
    "guide.dlSample": "Baixar exemplo-doctex.tex ↓",
    "guide.dlApp": "Baixar App Desktop (v0.1.1 Tudo-em-Um)",
    "guide.zoom": "Clique para ampliar",
    "guide.s1.title": "Instale o App e aguarde a preparação automática (offline)",
    "guide.s1.desc":
      "Baixe o instalador <strong>Tudo-em-Um</strong> para o seu sistema acima e abra o <strong>DocTeX</strong>. Na 1ª execução, o próprio app extrai o <strong>TinyTeX</strong> embutido e instala as <strong>13 fontes CMU</strong> automaticamente (100% offline, ~10 segundos), já com <strong>Pandoc 3.15</strong> integrado.",
    "guide.s1.tip":
      "<strong>Já tem TeX Live, MacTeX ou MiKTeX?</strong> O DocTeX detecta e preserva sua instalação existente sem sobrescrever nada. No macOS (sem certificado pago), abra na 1ª vez com clique direito → <em>Abrir</em>.",
    "guide.s2.title": "Arraste o exemplo-doctex.tex e escolha o perfil",
    "guide.s2.desc":
      "Volte à aba <strong>Compilar</strong> e arraste o arquivo <code>exemplo-doctex.tex</code> (ou qualquer artigo/relatório seu) para a área pontilhada. Escolha o modo <strong>Fiel ao PDF 1:1</strong> (ou <em>ABNT</em> / <em>IEEE</em> / <em>Corporativo</em>) e clique em <strong>Compilar para DOCX</strong>.",
    "guide.s2.tip":
      "<strong>Dica:</strong> deixe marcada a opção <em>Executar motor TeX (LuaLaTeX)</em> para espelhar margens reais, contadores <code>.aux</code> e gráficos vetoriais <code>TikZ</code>.",
    "guide.s3.title": "Acompanhe o pipeline 4/4 e o selo OPC Tier 0",
    "guide.s3.desc":
      "O DocTeX exibe o tempo de cada estágio (Preparação, Motor TeX + IR, Emissor OOXML/OMML e Validação OPC) e confirma o selo verde <strong>OPC Tier 0 Válido</strong> — garantindo abertura limpa no Word sem avisos de reparo.",
    "guide.s3.tip":
      "Clique em <strong>Abrir DOCX</strong> ou <strong>Abrir PDF de referência</strong> para comparar os dois documentos lado a lado.",
    "guide.s4.title": "Inspecione diagnósticos clicáveis (se houver avisos)",
    "guide.s4.desc":
      "Ao testar projetos mais complexos, qualquer macro ou pacote ainda sem suporte completo aparece na aba <strong>Diagnósticos</strong>. Clique em um item para abrir o <em>Inspetor de Código-Fonte</em> com a linha exata destacada e a sugestão de correção.",
    "guide.s4.tip":
      "Você também pode ativar a opção <em>Salvar relatório técnico report-schema v2</em> para anexar o JSON completo em uma Issue do GitHub.",
    "guide.s5.title": "Valide no Microsoft Word e envie seu feedback",
    "guide.s5.desc":
      "Abra o <code>.docx</code> no Microsoft Word (ou LibreOffice Writer) e confira quatro pontos essenciais: clique na equação <code>(1)</code> para editá-la no editor nativo <strong>OMML</strong>, pressione <code>Ctrl+A</code> / <code>Cmd+A</code> e depois <code>F9</code> para atualizar campos <code>SEQ</code>/<code>REF</code>, e compare margens, tabela e caixa <code>tcolorbox</code> com o PDF.",
    "guide.s5.ctaFidelity": "Relatar divergência PDF × Word →",
    "guide.s5.ctaDiscuss": "Compartilhar resultado nas Discussions",
    "comm.eyebrow": "Open-Source & Comunidade",
    "rm.eyebrow": "Plano de Desenvolvimento Aberto",
    "rm.title": "Roadmap público e Issues prontas para contribuir",
    "rm.subtitle":
      "Acompanhe a evolução do DocTeX e escolha uma Issue aberta para ajudar a construir o próximo marco.",
    "rm.m1.status": "Entregue",
    "rm.m1.title": "Base Completa + App Desktop",
    "rm.m1.i1": "LuaLaTeX ground truth, IR v1 e OMML nativo",
    "rm.m1.i2": "Campos dinâmicos SEQ, REF, TOC e TikZ/PGFPlots SVG",
    "rm.m1.i3": "Perfis Fiel 1:1, ABNT, IEEE, Corporativo e M13 Callouts",
    "rm.m1.i4": "App Desktop Tauri v2, CLI <code>doctex</code> e validação OPC Tier 0",
    "rm.m2.status": "Entregue",
    "rm.m2.title": "Tudo-em-Um & Polimento",
    "rm.m2.i1": "Instalador Tudo-em-Um (Pandoc 3.15 + TinyTeX + 13 fontes CMU offline) (#59)",
    "rm.m2.i2": "Botão “Relatar problema” e novos ícones oficiais no App Desktop (#34)",
    "rm.m2.i3": "Guia passo a passo com vídeo, capturas reais e <code>exemplo-doctex.tex</code>",
    "rm.m3.status": "Próxima",
    "rm.m3.title": "Módulos Acadêmicos & ABNT",
    "rm.m3.i1": "<code>biblatex</code> / <code>biber</code> e citações <code>abntex2cite</code> (M22)",
    "rm.m3.i2": "Subfiguras (<code>subcaption</code>), <code>abntex2</code> pré/pós-textual e Quadros",
    "rm.m3.i3": "Algoritmos (<code>algorithm2e</code>), <code>siunitx</code>/<code>mhchem</code> e <code>listings</code>/<code>minted</code>",
    "rm.m4.status": "Futuro",
    "rm.m4.title": "Preview & Distribuição Global",
    "rm.m4.i1": "Pré-visualização lado a lado PDF × DOCX no Desktop (ADR 0004)",
    "rm.m4.i2": "Glossários, Índice Remissivo (<code>XE</code>/<code>INDEX</code>) e revisões (<code>changes</code>)",
    "rm.m4.i3": "Homebrew, Winget, crates.io, auto-updater e assinatura de código",
    "rm.boardTitle": "Pegue uma Issue para desenvolver",
    "rm.boardSub":
      "Sincronizado em tempo real com o GitHub Issues — escolha uma tarefa disponível e comente para assumir.",
    "rm.fAll": "Todas",
    "rm.fGoodFirst": "Good First Issue",
    "rm.fEditorial": "Editorial",
    "rm.fTex": "TeX & Corpus",
    "rm.fDesktop": "Desktop",
    "rm.matrixHint":
      'Consulte a matriz completa de 38 módulos em <a href="https://github.com/lsodias/DocTeX/blob/main/docs/ELEMENTS_MATRIX.md" target="_blank" rel="noopener noreferrer"><code>docs/ELEMENTS_MATRIX.md</code></a> e o guia passo a passo em <a href="https://github.com/lsodias/DocTeX/blob/main/CONTRIBUTING.md" target="_blank" rel="noopener noreferrer"><code>CONTRIBUTING.md</code></a>.',
    "rm.viewAll": "Ver todas no GitHub ↗",
    "rm.available": "Disponível",
    "rm.inProgress": "Atribuída",
    "rm.claim": "Ver e assumir Issue →",
    "rm.empty": "Nenhuma Issue aberta para este filtro no momento.",
    "rm.qsEyebrow": "Comece em 3 minutos",
    "rm.qsTitle": "Como escolher uma Issue e enviar seu Pull Request",
    "rm.qsFork": "Fazer Fork no GitHub ↗",
    "rm.qsGuide": "Guia completo (CONTRIBUTING.md)",
    "rm.qs1Title": "1. Reserve a Issue",
    "rm.qs1Desc":
      'Escolha um card acima (<code>good first issue</code> para começar) e comente <em>“Quero assumir”</em>.',
    "rm.qs2Title": "2. Faça o Fork e valide",
    "rm.qs2Desc":
      "Clone seu fork e rode <code>doctex doctor</code> + <code>cargo test</code> para validar o ambiente local.",
    "rm.qs3Title": "3. Use o molde M13",
    "rm.qs3Desc":
      "Implemente em <code>elements/</code> + micro-fixture em <code>tests/elements/</code> seguindo o módulo M13.",
    "rm.qs4Title": "4. Abra o Pull Request",
    "rm.qs4Desc":
      "Vincule com <code>Closes #N</code> e acompanhe a CI automática nos 3 SOs (Ubuntu, macOS, Windows).",
    "rm.qsCopy": "Copiar comandos",
    "comm.title": "Ajude a construir o melhor compilador LaTeX → Word",
    "comm.subtitle":
      "Testou com o seu artigo ou relatório real? Cada relato ajuda a evoluir a fidelidade do DocTeX.",
    "c1.title": "Relatar Divergência Visual",
    "c1.desc": "Envie o trecho <code>.tex</code> e um comparativo PDF × Word para corrigirmos a fidelidade.",
    "c1.cta": "Abrir formulário de fidelidade →",
    "c2.title": "Reportar Bug",
    "c2.desc": "Erros de compilação, avisos no Word ou falhas na CLI e no App Desktop.",
    "c2.cta": "Abrir relato de bug →",
    "c3.title": "GitHub Discussions",
    "c3.desc": "Tire dúvidas, compartilhe templates ABNT/IEEE e proponha novos módulos LaTeX.",
    "c3.cta": "Participar das discussões →",
    "c4.title": "Contribuir com Código",
    "c4.desc": "Arquitetura modular por elementos textuais (ADR 0003) em Rust + testes nos 3 SOs.",
    "c4.cta": "Ler guia de contribuição →",
    "footer.license": "Software livre sob licença MIT",
    "footer.arch": "Arquitetura",
    "footer.sec": "Segurança",
    heroBtn: (os, tag) =>
      ({
        macos: [`Baixar para macOS (${tag})`, ".dmg universal"],
        windows: [`Baixar para Windows (${tag})`, ".exe instalador"],
        linux: [`Baixar para Linux (${tag})`, ".deb x86_64"],
      }[os] || [`Baixar DocTeX ${tag}`, "macOS • Windows • Linux"]),
    releasePill: (tag) => `${tag} • Release Público`,
    dlNote: (tag) => `Versão atual: <strong>${tag}</strong> — binários nativos verificados por <code>SHA256SUMS.txt</code>.`,
  },
  en: {
    "nav.features": "Features",
    "nav.arch": "Architecture",
    "nav.how": "How it works",
    "nav.download": "Download",
    "nav.guide": "How to test",
    "nav.roadmap": "Roadmap",
    "nav.community": "Community",
    "hero.badge": "Open-Source MIT • All-in-One (Zero Dependencies)",
    "hero.title": "From LaTeX to native Word — without breaking equations, references, or layout.",
    "hero.subtitle":
      "<strong>DocTeX</strong> is a free, cross-platform compiler powered by real <code>LuaLaTeX</code> ground truth to emit editable <code>.docx</code> documents with 1:1 visual fidelity to the PDF.",
    "hero.allDownloads": "All platforms & CLI",
    "hero.micro":
      "Free forever • Universal macOS (.dmg), Windows (.exe/.msi), Linux (.deb/.AppImage), and the <code>doctex</code> CLI.",
    "features.eyebrow": "Built for real fidelity",
    "features.title": "Solves the “last 10%” where generic converters break",
    "features.subtitle":
      "Designed for scientific papers, theses, and corporate technical reports reviewed in Microsoft Word.",
    "f1.title": "100% Editable OMML Equations",
    "f1.desc":
      "Native Rust translator for inline and display math (<code>equation</code>, <code>align</code>, <code>gather</code>, <code>cases</code>, matrices) editable in Word's native equation editor.",
    "f2.title": "Dynamic SEQ, REF & TOC Fields",
    "f2.desc":
      "Uses official LuaLaTeX <code>.aux</code> counters for clean opening without Word security prompts while keeping dynamic fields updatable via <code>F9</code>.",
    "f3.title": "Vector TikZ, PGFPlots & PDFs",
    "f3.desc":
      "Parallel vector externalization to SVG (<code>dvisvgm --no-fonts</code> / <code>pdftocairo</code>) embedded as <code>asvg:svgBlip</code> with automatic 2× PNG fallback.",
    "f4.title": "1:1 Fidelity + ABNT & IEEE Profiles",
    "f4.desc":
      "Mirrors LaTeX margins, indents, <code>CMU Serif</code>, <code>xcolor</code>, <code>longtable</code>, <code>fancyhdr</code>, and <code>tcolorbox</code> — or applies ABNT, IEEE, Corporate, and custom <code>--template</code>.",
    "f5.title": "Lightweight Tauri v2 Desktop App",
    "f5.desc":
      "Drag and drop <code>.tex</code> files or project folders, track per-stage progress, click diagnostics to inspect exact source lines, and install TinyTeX + CMU fonts in 1 click.",
    "f6.title": "Native OPC Validator & CLI",
    "f6.desc":
      "Every <code>.docx</code> passes Tier 0 XML/OPC validation (zero Word repair dialogs). The <code>doctex</code> CLI provides <code>validate</code>, <code>--report-schema v2</code>, and <code>--json</code> for CI.",
    "how.eyebrow": "Hybrid Architecture",
    "how.title": "Why does DocTeX achieve 1:1 fidelity to the PDF?",
    "how.subtitle":
      "Instead of guessing LaTeX layout, DocTeX runs the real TeX engine in an isolated sandbox and emits clean OOXML.",
    "s1.title": "Isolated TeX Engine",
    "s1.desc":
      "Runs <code>LuaLaTeX</code> (<code>--no-shell-escape</code>) and <code>BibTeX</code> in a temp sandbox to extract true page geometry, <code>.aux</code>, and <code>.bbl</code>.",
    "s2.title": "Graphics & Canonical IR v1",
    "s2.desc":
      "Expands custom macros, externalizes <code>TikZ</code>/<code>PGFPlots</code> in parallel, and validates against the <code>ir-v1</code> JSON Schema.",
    "s3.title": "OMML & OOXML Emitter",
    "s3.desc":
      "Emits modular <code>word/document.xml</code> by textual element family, native OMML math, <code>fancyhdr</code> headers, and <code>SEQ</code>/<code>REF</code>/<code>TOC</code> fields.",
    "s4.title": "Tier 0 OPC Validation",
    "s4.desc":
      "Audits ZIP integrity, DTD-free XML, internal relationships, and unique IDs before delivering a Word-ready <code>.docx</code>.",
    "arch.eyebrow": "Strategy & Open Engineering",
    "arch.title": "How we solve LaTeX → DOCX conversion",
    "arch.subtitle":
      "LaTeX is a Turing-complete macro and box language; Word (OOXML) is a declarative XML/ZIP format. Here is why we built a modular hybrid compiler.",
    "arch.c1.tag": "Approach 1 • Limited",
    "arch.c1.title": "Purely symbolic converters",
    "arch.c1.desc":
      "Try to parse <code>.tex</code> without running TeX. Result: wrong counters, ignored custom macros, dropped <code>TikZ</code> diagrams, and generic margins.",
    "arch.c2.tag": "Approach 2 • Uneditable",
    "arch.c2.title": "PDF-to-DOCX conversion",
    "arch.c2.desc":
      "Approximates visual appearance but destroys document semantics: loose text boxes, broken/raster equations, and zero dynamic <code>SEQ</code>/<code>REF</code> fields.",
    "arch.c3.tag": "DocTeX Strategy • Hybrid",
    "arch.c3.title": "Real TeX Engine + Canonical IR v1 + OOXML Emitter",
    "arch.c3.desc":
      "Runs real sandboxed <code>LuaLaTeX</code> as ground truth for geometry, <code>.aux</code>, and <code>.bbl</code>, decouples frontends via <strong>Canonical IR v1</strong>, and emits Tier-0 validated <strong>native OMML + OOXML</strong>.",
    "arch.topoTitle": "Modular Topology: 7 Rust Crates + Tauri v2 Desktop App",
    "arch.topoSub":
      "Each textual element family (<code>M01–M29</code>, ADR 0003) lives in mirrored <code>elements/</code> submodules, enabling conflict-free parallel contributions.",
    "arch.docMd": "ARCHITECTURE.md ↗",
    "arch.docPdf": "Technical PDF ↗",
    "arch.cr1": "Canonical IR v1, deterministic bookmarks, and JSON Schema validation.",
    "arch.cr2": "Sandboxed LuaLaTeX/BibTeX, layout probe, <code>.aux</code>/<code>.bbl</code>/<code>.log</code> parsers, and TinyTeX/CTAN.",
    "arch.cr3": "Parallel vector externalization for TikZ, PGFPlots, and <code>.pdf</code>/<code>.eps</code> → SVG + 2× PNG.",
    "arch.cr4": "Preprocessor, custom macro expander, pluggable <code>trait TexFrontend</code>, and <code>elements/</code> modules.",
    "arch.cr5": "Native LaTeX Math → OMML compiler (<code>m:oMath</code> / <code>m:oMathPara</code>) for Word.",
    "arch.cr6": "Modular OOXML emitter, 1:1/ABNT/IEEE profiles, hardened <code>--template</code>, and Tier 0 OPC validator.",
    "arch.cr7": "<code>doctex</code> CLI binary, report v2 (<code>--json</code>), and CMU OpenType font normalizer.",
    "arch.cr8": "Cross-platform UI consuming <code>core/*</code> directly, clickable diagnostics, and offline All-in-One runtime (Pandoc + TinyTeX + CMU).",
    "arch.adrsLabel": "Architecture Decision Records (ADRs):",
    "arch.sugEyebrow": "Open Suggestions Space",
    "arch.sugTitle": "Have ideas to improve our architecture or conversion strategy?",
    "arch.sugDesc":
      "We welcome TeX/LaTeX specialists, Rust engineers, researchers, and Word reviewers. Propose pluggable frontends (such as <code>LaTeXML</code> or <code>luamml</code>), IR v1 improvements, 1:1 fidelity ideas, or new textual modules!",
    "arch.sugBtnArch": "Suggest architecture improvement →",
    "arch.sugBtnStrat": "Propose conversion strategy idea",
    "arch.sugBtnMod": "Propose new LaTeX module",
    "dl.eyebrow": "Official Download",
    "dl.title": "Download DocTeX for free",
    "dl.recommended": "Recommended",
    "dl.macosDesc": "Apple Silicon (M1–M4) & Intel • macOS 11+ • All-in-One (Pandoc + TinyTeX + CMU)",
    "dl.macosCli": "Universal binary + ABNT/IEEE templates + TinyTeX script • 3.5 MB",
    "dl.macosHint":
      "<strong>First launch (unsigned):</strong> right-click <code>DocTeX.app</code> → <strong>Open</strong> (or allow under <em>System Settings → Privacy & Security</em>).",
    "dl.winExe": "All-in-One per-user installer (no admin • Pandoc + TinyTeX + CMU bundled)",
    "dl.winOther": "Windows Installer (.msi) or standalone <code>doctex.exe</code> CLI",
    "dl.winHint":
      "<strong>SmartScreen (unsigned):</strong> on first launch, click <strong>More info</strong> → <strong>Run anyway</strong>.",
    "dl.linuxDeb": "Ubuntu 24.04 / Debian x86_64 • All-in-One (Pandoc + TinyTeX + CMU)",
    "dl.linuxOther": "Portable All-in-One AppImage for any Linux distro or <code>doctex</code> CLI",
    "dl.cliIntro":
      "Use the <code>doctex</code> CLI in your terminal or CI/CD pipelines to compile and validate documents automatically:",
    "dl.copy": "Copy commands",
    "dl.copied": "Copied!",
    "dl.prereq":
      '<strong>All-in-One Installer (Zero dependencies):</strong> the Desktop App bundles <strong>Pandoc 3.15</strong>, <strong>TinyTeX</strong> (with <code>LuaLaTeX</code>, <code>TikZ</code>, <code>tcolorbox</code>, <code>biber</code>), and all <strong>13 CMU fonts</strong> — automatic offline setup on first launch! <em>(Standalone CLI only requires Pandoc + TeX.)</em>',
    "guide.eyebrow": "Hands-On Guide • 2 minutes",
    "guide.title": "Step-by-step: how to test DocTeX",
    "guide.subtitle":
      "Watch the 26-second walkthrough video, download the ready-to-compile sample <code>.tex</code>, and verify 1:1 fidelity of the generated <code>.docx</code> in Microsoft Word.",
    "guide.kitTag": "Official Test Kit",
    "guide.kitTitle": "Test right now with a ready .tex",
    "guide.kitDesc":
      "No need to prepare your own document first: download the official sample already verified with OMML equations, cross-references, a booktabs table, and a tcolorbox callout.",
    "guide.kit1": "Editable numbered equation in native <code>OMML</code>",
    "guide.kit2": "Dynamic <code>SEQ</code> / <code>REF</code> cross-references updatable with <code>F9</code>",
    "guide.kit3": "<code>booktabs</code> table with <code>xcolor</code> row shading",
    "guide.kit4": "Styled <code>tcolorbox</code> callout box (module M13)",
    "guide.dlSample": "Download exemplo-doctex.tex ↓",
    "guide.dlApp": "Download Desktop App (v0.1.1 All-in-One)",
    "guide.zoom": "Click to zoom",
    "guide.s1.title": "Install the App and let the offline setup finish",
    "guide.s1.desc":
      "Download the <strong>All-in-One</strong> installer for your OS above and launch <strong>DocTeX</strong>. On first launch, the app automatically extracts the bundled <strong>TinyTeX</strong> and installs all <strong>13 CMU fonts</strong> (100% offline, ~10 seconds), with <strong>Pandoc 3.15</strong> already built in.",
    "guide.s1.tip":
      "<strong>Already have TeX Live, MacTeX, or MiKTeX?</strong> DocTeX detects and preserves your existing installation untouched. On macOS (unsigned), right-click → <em>Open</em> on first launch.",
    "guide.s2.title": "Drag exemplo-doctex.tex and pick a style profile",
    "guide.s2.desc":
      "Switch to the <strong>Compile</strong> tab and drag <code>exemplo-doctex.tex</code> (or any paper/report of yours) onto the dropzone. Choose <strong>Faithful 1:1 PDF</strong> (or <em>ABNT</em> / <em>IEEE</em> / <em>Corporate</em>) and click <strong>Compile to DOCX</strong>.",
    "guide.s2.tip":
      "<strong>Tip:</strong> keep <em>Run TeX engine (LuaLaTeX)</em> checked to mirror real page margins, <code>.aux</code> counters, and vector <code>TikZ</code> graphics.",
    "guide.s3.title": "Watch the 4/4 pipeline and OPC Tier 0 badge",
    "guide.s3.desc":
      "DocTeX reports live timings for every stage (Preparation, TeX Engine + IR, OOXML/OMML Emitter, and OPC Validation) and confirms the green <strong>OPC Tier 0 Valid</strong> badge — guaranteeing clean Word opening with zero repair warnings.",
    "guide.s3.tip":
      "Click <strong>Open DOCX</strong> or <strong>Open reference PDF</strong> to inspect both documents side by side.",
    "guide.s4.title": "Inspect clickable diagnostics (when warnings occur)",
    "guide.s4.desc":
      "When testing complex projects, any macro or package with partial support is listed under <strong>Diagnostics</strong>. Click any entry to open the <em>Source Inspector</em> highlighting the exact line and suggested fix.",
    "guide.s4.tip":
      "You can also enable <em>Save report-schema v2 technical report</em> to attach the structured JSON to a GitHub Issue.",
    "guide.s5.title": "Verify in Microsoft Word and share your feedback",
    "guide.s5.desc":
      "Open the generated <code>.docx</code> in Microsoft Word (or LibreOffice Writer) and verify four checks: click equation <code>(1)</code> to edit it in the native <strong>OMML</strong> editor, press <code>Ctrl+A</code> / <code>Cmd+A</code> then <code>F9</code> to refresh <code>SEQ</code>/<code>REF</code> fields, and compare margins, table styling, and <code>tcolorbox</code> against the PDF.",
    "guide.s5.ctaFidelity": "Report PDF × Word mismatch →",
    "guide.s5.ctaDiscuss": "Share test results in Discussions",
    "comm.eyebrow": "Open-Source & Community",
    "rm.eyebrow": "Open Development Plan",
    "rm.title": "Public Roadmap & Ready-to-Claim Issues",
    "rm.subtitle":
      "Follow DocTeX's evolution and pick an open Issue to help build the next milestone.",
    "rm.m1.status": "Shipped",
    "rm.m1.title": "Core Compiler + Desktop App",
    "rm.m1.i1": "LuaLaTeX ground truth, canonical IR v1, and native OMML math",
    "rm.m1.i2": "Dynamic SEQ, REF, TOC fields and vector TikZ/PGFPlots SVG",
    "rm.m1.i3": "1:1 Faithful, ABNT, IEEE, Corporate profiles and M13 Callouts",
    "rm.m1.i4": "Tauri v2 Desktop App, <code>doctex</code> CLI, and Tier 0 OPC validator",
    "rm.m2.status": "Shipped",
    "rm.m2.title": "All-in-One & Polish",
    "rm.m2.i1": "Offline All-in-One installer (Pandoc 3.15 + TinyTeX + 13 CMU fonts) (#59)",
    "rm.m2.i2": "In-app 'Report issue' button and official SVG icons in Desktop (#34)",
    "rm.m2.i3": "Interactive step-by-step guide with video, screenshots, and <code>exemplo-doctex.tex</code>",
    "rm.m3.status": "Next",
    "rm.m3.title": "Academic & ABNT Modules",
    "rm.m3.i1": "<code>biblatex</code> / <code>biber</code> and <code>abntex2cite</code> citations (M22)",
    "rm.m3.i2": "Subfigures (<code>subcaption</code>), <code>abntex2</code> front/back matter & Frames",
    "rm.m3.i3": "Algorithms (<code>algorithm2e</code>), <code>siunitx</code>/<code>mhchem</code> & <code>listings</code>/<code>minted</code>",
    "rm.m4.status": "Future",
    "rm.m4.title": "Preview & Global Distribution",
    "rm.m4.i1": "Side-by-side PDF × DOCX Preview Level B in Desktop (ADR 0004)",
    "rm.m4.i2": "Glossaries, Back-of-Book Index (<code>XE</code>/<code>INDEX</code>) & tracked changes",
    "rm.m4.i3": "Homebrew, Winget, crates.io, auto-updater & code signing",
    "rm.boardTitle": "Pick an Issue to work on",
    "rm.boardSub":
      "Synced live with GitHub Issues — pick an available task and leave a comment to claim it.",
    "rm.fAll": "All",
    "rm.fGoodFirst": "Good First Issue",
    "rm.fEditorial": "Editorial",
    "rm.fTex": "TeX & Corpus",
    "rm.fDesktop": "Desktop",
    "rm.matrixHint":
      'Explore the full 38-module matrix in <a href="https://github.com/lsodias/DocTeX/blob/main/docs/ELEMENTS_MATRIX.md" target="_blank" rel="noopener noreferrer"><code>docs/ELEMENTS_MATRIX.md</code></a> and the contributor guide in <a href="https://github.com/lsodias/DocTeX/blob/main/CONTRIBUTING.md" target="_blank" rel="noopener noreferrer"><code>CONTRIBUTING.md</code></a>.',
    "rm.viewAll": "View all on GitHub ↗",
    "rm.available": "Available",
    "rm.inProgress": "Assigned",
    "rm.claim": "Inspect & claim Issue →",
    "rm.empty": "No open Issues match this filter right now.",
    "rm.qsEyebrow": "Start in 3 minutes",
    "rm.qsTitle": "How to pick an Issue and open your Pull Request",
    "rm.qsFork": "Fork on GitHub ↗",
    "rm.qsGuide": "Full guide (CONTRIBUTING.md)",
    "rm.qs1Title": "1. Claim the Issue",
    "rm.qs1Desc":
      'Pick a card above (<code>good first issue</code> to start) and leave a quick comment to claim it.',
    "rm.qs2Title": "2. Fork & verify",
    "rm.qs2Desc":
      "Clone your fork and run <code>doctex doctor</code> + <code>cargo test</code> to verify your setup.",
    "rm.qs3Title": "3. Follow the M13 template",
    "rm.qs3Desc":
      "Implement under <code>elements/</code> + a micro-fixture in <code>tests/elements/</code> mirroring module M13.",
    "rm.qs4Title": "4. Open your Pull Request",
    "rm.qs4Desc":
      "Reference <code>Closes #N</code> and watch the automated 3-OS CI (Ubuntu, macOS, Windows).",
    "rm.qsCopy": "Copy commands",
    "comm.title": "Help build the best LaTeX → Word compiler",
    "comm.subtitle":
      "Tried it on your real paper or report? Every report directly improves DocTeX fidelity.",
    "c1.title": "Report Fidelity Mismatch",
    "c1.desc": "Share a minimal <code>.tex</code> snippet and PDF × Word comparison so we can fix visual gaps.",
    "c1.cta": "Open fidelity form →",
    "c2.title": "Report a Bug",
    "c2.desc": "Compilation errors, Word repair warnings, or CLI / Desktop issues.",
    "c2.cta": "Open bug report →",
    "c3.title": "GitHub Discussions",
    "c3.desc": "Ask questions, share ABNT/IEEE templates, and suggest new LaTeX modules.",
    "c3.cta": "Join discussions →",
    "c4.title": "Contribute Code",
    "c4.desc": "Modular textual-element architecture (ADR 0003) in Rust with 3-OS CI.",
    "c4.cta": "Read contributing guide →",
    "footer.license": "Free open-source software under MIT License",
    "footer.arch": "Architecture",
    "footer.sec": "Security",
    heroBtn: (os, tag) =>
      ({
        macos: [`Download for macOS (${tag})`, "Universal .dmg"],
        windows: [`Download for Windows (${tag})`, ".exe installer"],
        linux: [`Download for Linux (${tag})`, ".deb x86_64"],
      }[os] || [`Download DocTeX ${tag}`, "macOS • Windows • Linux"]),
    releasePill: (tag) => `${tag} • Public Release`,
    dlNote: (tag) => `Current release: <strong>${tag}</strong> — native binaries verified via <code>SHA256SUMS.txt</code>.`,
  },
};

function detectOS() {
  const ua = (navigator.userAgentData?.platform || navigator.platform || navigator.userAgent || "").toLowerCase();
  if (ua.includes("mac")) return "macos";
  if (ua.includes("win")) return "windows";
  if (ua.includes("linux")) return "linux";
  return "macos";
}

const FALLBACK_ISSUES = [
  {
    number: 35,
    title: "[v0.2.0] M22: Suporte a biblatex/biber e citações abntex2cite",
    html_url: `https://github.com/${REPO}/issues/35`,
    labels: ["trilha:tex-corpus", "help wanted"],
    assigned: false,
  },
  {
    number: 36,
    title: "[v0.2.0] M04a: Suporte a subfiguras (subfigure e subcaption)",
    html_url: `https://github.com/${REPO}/issues/36`,
    labels: ["trilha:editorial", "help wanted"],
    assigned: false,
  },
  {
    number: 37,
    title: "[v0.2.0] M08 + M05b: Elementos pré/pós-textuais ABNT (abntex2) e Quadros",
    html_url: `https://github.com/${REPO}/issues/37`,
    labels: ["trilha:editorial", "help wanted"],
    assigned: false,
  },
  {
    number: 38,
    title: "[v0.2.0] M16: Suporte a Algoritmos e Pseudocódigo (algorithm2e / algorithmicx + LOA)",
    html_url: `https://github.com/${REPO}/issues/38`,
    labels: ["trilha:editorial", "help wanted"],
    assigned: false,
  },
  {
    number: 39,
    title: "[v0.2.0] M18: Notação científica especializada (siunitx e química mhchem)",
    html_url: `https://github.com/${REPO}/issues/39`,
    labels: ["trilha:editorial", "good first issue", "help wanted"],
    assigned: false,
  },
  {
    number: 40,
    title: "[v0.2.0] M15: Blocos de código-fonte com legenda, numeração e lista (listings / minted + LOL)",
    html_url: `https://github.com/${REPO}/issues/40`,
    labels: ["trilha:editorial", "good first issue", "help wanted"],
    assigned: false,
  },
  {
    number: 41,
    title: "[v0.3.0] Desktop Preview Nível B: Comparação visual lado a lado PDF × DOCX (ADR 0004)",
    html_url: `https://github.com/${REPO}/issues/41`,
    labels: ["trilha:desktop", "help wanted"],
    assigned: false,
  },
  {
    number: 42,
    title: "[v1.0.0] Distribuição via Homebrew, Winget, crates.io e assinatura de código",
    html_url: `https://github.com/${REPO}/issues/42`,
    labels: ["trilha:desktop", "help wanted"],
    assigned: false,
  },
];

const state = {
  lang: localStorage.getItem("doctex-lang") || (navigator.language?.toLowerCase().startsWith("pt") ? "pt" : "en"),
  os: detectOS(),
  tag: FALLBACK_VERSION,
  issueFilter: "all",
  issues: FALLBACK_ISSUES,
  assets: {
    macosDmg: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.1_universal.dmg`,
    macosCli: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/doctex-cli-${FALLBACK_VERSION}-macos-universal.tar.gz`,
    winExe: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.1_x64-setup.exe`,
    winMsi: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.1_x64_en-US.msi`,
    winCli: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/doctex-cli-${FALLBACK_VERSION}-windows-x86_64.zip`,
    linuxDeb: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.1_amd64.deb`,
    linuxAppImage: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.1_amd64.AppImage`,
    linuxCli: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/doctex-cli-${FALLBACK_VERSION}-linux-x86_64.tar.gz`,
    checksums: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/SHA256SUMS.txt`,
  },
};

function applyLanguage(lang) {
  state.lang = STRINGS[lang] ? lang : "pt";
  localStorage.setItem("doctex-lang", state.lang);
  document.documentElement.lang = state.lang === "pt" ? "pt-BR" : "en";

  const dict = STRINGS[state.lang];
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.dataset.i18n;
    if (dict[key]) el.innerHTML = dict[key];
  });

  document.querySelectorAll(".lang-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.lang === state.lang);
  });

  renderReleaseUI();
  renderIssues();
}

function escapeHtml(text) {
  return String(text ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function renderIssues() {
  const container = document.getElementById("issues-list");
  if (!container) return;
  const dict = STRINGS[state.lang];
  const filtered = state.issues.filter((issue) => {
    if (state.issueFilter === "all") return true;
    return issue.labels.includes(state.issueFilter);
  });

  if (filtered.length === 0) {
    container.innerHTML = `<p class="issues-sub">${escapeHtml(dict["rm.empty"])}</p>`;
    return;
  }

  container.innerHTML = filtered
    .map((issue) => {
      const stateClass = issue.assigned ? "taken" : "open";
      const stateText = issue.assigned ? dict["rm.inProgress"] : dict["rm.available"];
      const visibleLabels = issue.labels.filter((l) => l !== "enhancement" && l !== "help wanted");
      const labelsHtml = visibleLabels
        .map(
          (l) =>
            `<span class="ilabel${l === "good first issue" ? " good" : ""}">${escapeHtml(l)}</span>`
        )
        .join("");
      return `
        <a class="issue-card" href="${escapeHtml(issue.html_url)}" target="_blank" rel="noopener noreferrer">
          <div class="issue-top">
            <span class="issue-num">#${issue.number}</span>
            <span class="issue-state ${stateClass}">${escapeHtml(stateText)}</span>
          </div>
          <h4 class="issue-title">${escapeHtml(issue.title)}</h4>
          <div class="issue-labels">${labelsHtml}</div>
          <span class="issue-cta">${escapeHtml(dict["rm.claim"])}</span>
        </a>
      `;
    })
    .join("");
}

async function fetchOpenIssues() {
  try {
    const resp = await fetch(
      `https://api.github.com/repos/${REPO}/issues?state=open&per_page=30&sort=created&direction=asc`,
      { headers: { Accept: "application/vnd.github+json" } }
    );
    if (!resp.ok) return;
    const data = await resp.json();
    if (!Array.isArray(data)) return;

    const onlyIssues = data
      .filter((item) => !item.pull_request)
      .map((item) => ({
        number: item.number,
        title: item.title,
        html_url: item.html_url,
        labels: Array.isArray(item.labels) ? item.labels.map((l) => l.name) : [],
        assigned: Array.isArray(item.assignees) && item.assignees.length > 0,
      }));
    if (onlyIssues.length > 0) {
      state.issues = onlyIssues;
      renderIssues();
    }
  } catch {
    // Mantém FALLBACK_ISSUES caso a API pública do GitHub esteja indisponível.
  }
}

function selectPlatformTab(platform) {
  document.querySelectorAll(".ptab").forEach((btn) => {
    const active = btn.dataset.platform === platform;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
  document.querySelectorAll(".platform-panel").forEach((panel) => {
    panel.classList.toggle("active", panel.id === `panel-${platform}`);
  });
}

function renderReleaseUI() {
  const dict = STRINGS[state.lang];
  const [label, meta] = dict.heroBtn(state.os, state.tag);
  const heroBtn = document.getElementById("hero-download-btn");
  const primaryHref =
    state.os === "windows"
      ? state.assets.winExe
      : state.os === "linux"
        ? state.assets.linuxDeb
        : state.assets.macosDmg;

  heroBtn.href = primaryHref;
  document.getElementById("hero-download-label").textContent = label;
  document.getElementById("hero-download-meta").textContent = meta;
  document.getElementById("release-pill").textContent = dict.releasePill(state.tag);
  document.getElementById("dl-version-note").innerHTML = dict.dlNote(state.tag);

  const linkMap = {
    "link-macos-dmg": state.assets.macosDmg,
    "link-macos-cli": state.assets.macosCli,
    "link-win-exe": state.assets.winExe,
    "link-win-msi": state.assets.winMsi,
    "link-win-cli": state.assets.winCli,
    "link-linux-deb": state.assets.linuxDeb,
    "link-linux-appimage": state.assets.linuxAppImage,
    "link-linux-cli": state.assets.linuxCli,
    "link-checksums": state.assets.checksums,
  };
  for (const [id, url] of Object.entries(linkMap)) {
    const el = document.getElementById(id);
    if (el && url) el.href = url;
  }
}

async function fetchLatestRelease() {
  try {
    const resp = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!resp.ok) return;
    const data = await resp.json();
    if (!data?.tag_name || !Array.isArray(data.assets)) return;

    state.tag = data.tag_name;
    const find = (predicate) => data.assets.find((a) => predicate(a.name))?.browser_download_url;
    state.assets = {
      macosDmg: find((n) => n.endsWith("_universal.dmg")) || state.assets.macosDmg,
      macosCli: find((n) => n.includes("macos") && n.endsWith(".tar.gz")) || state.assets.macosCli,
      winExe: find((n) => n.endsWith("-setup.exe")) || state.assets.winExe,
      winMsi: find((n) => n.endsWith(".msi")) || state.assets.winMsi,
      winCli: find((n) => n.includes("windows") && n.endsWith(".zip")) || state.assets.winCli,
      linuxDeb: find((n) => n.endsWith(".deb")) || state.assets.linuxDeb,
      linuxAppImage: find((n) => n.startsWith("DocTeX_") && n.endsWith(".AppImage")) || state.assets.linuxAppImage,
      linuxCli: find((n) => n.includes("linux") && n.endsWith(".tar.gz")) || state.assets.linuxCli,
      checksums: find((n) => n === "SHA256SUMS.txt") || state.assets.checksums,
    };
    renderReleaseUI();
  } catch {
    // Mantém links estáticos de fallback v0.1.0 caso o navegador esteja offline ou rate-limited.
  }
}

function init() {
  document.querySelectorAll(".lang-btn").forEach((btn) => {
    btn.addEventListener("click", () => applyLanguage(btn.dataset.lang));
  });
  document.querySelectorAll(".ptab").forEach((btn) => {
    btn.addEventListener("click", () => selectPlatformTab(btn.dataset.platform));
  });
  document.querySelectorAll("#issue-filters .ifilter").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.issueFilter = btn.dataset.filter;
      document
        .querySelectorAll("#issue-filters .ifilter")
        .forEach((el) => el.classList.toggle("active", el === btn));
      renderIssues();
    });
  });

  const copyBtn = document.getElementById("btn-copy-cli");
  copyBtn?.addEventListener("click", async () => {
    const text = document.getElementById("cli-snippet")?.textContent || "";
    try {
      await navigator.clipboard.writeText(text);
      const dict = STRINGS[state.lang];
      copyBtn.textContent = dict["dl.copied"];
      setTimeout(() => {
        copyBtn.textContent = STRINGS[state.lang]["dl.copy"];
      }, 1800);
    } catch {
      // Fallback silencioso
    }
  });

  const copyContribBtn = document.getElementById("btn-copy-contrib");
  copyContribBtn?.addEventListener("click", async () => {
    const text = document.getElementById("contrib-snippet")?.textContent || "";
    try {
      await navigator.clipboard.writeText(text);
      const dict = STRINGS[state.lang];
      copyContribBtn.textContent = dict["dl.copied"];
      setTimeout(() => {
        copyContribBtn.textContent = STRINGS[state.lang]["rm.qsCopy"];
      }, 1800);
    } catch {
      // Fallback silencioso
    }
  });

  const lightbox = document.getElementById("guide-lightbox");
  const lightboxImg = document.getElementById("lightbox-img");
  const lightboxCaption = document.getElementById("lightbox-caption");

  function closeLightbox() {
    if (!lightbox) return;
    lightbox.hidden = true;
    document.body.style.overflow = "";
  }

  document.querySelectorAll(".guide-shot").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (!lightbox || !lightboxImg || !lightboxCaption) return;
      const src = btn.dataset.lightboxSrc || "";
      const key = btn.dataset.lightboxI18n || "";
      const caption = STRINGS[state.lang]?.[key] || btn.querySelector("img")?.alt || "";
      lightboxImg.src = src;
      lightboxImg.alt = caption;
      lightboxCaption.textContent = caption;
      lightbox.hidden = false;
      document.body.style.overflow = "hidden";
    });
  });

  lightbox?.querySelectorAll("[data-lightbox-close]").forEach((el) => {
    el.addEventListener("click", closeLightbox);
  });

  document.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape" && lightbox && !lightbox.hidden) {
      closeLightbox();
    }
  });

  selectPlatformTab(state.os);
  applyLanguage(state.lang);
  fetchLatestRelease();
  fetchOpenIssues();
}

init();
