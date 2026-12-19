const REPO = "lsodias/DocTeX";
const FALLBACK_VERSION = "v0.1.0";

const STRINGS = {
  pt: {
    "nav.features": "Recursos",
    "nav.how": "Como funciona",
    "nav.download": "Download",
    "nav.community": "Comunidade",
    "hero.badge": "Open-Source MIT • Rust + Tauri v2",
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
    "dl.eyebrow": "Download Oficial",
    "dl.title": "Baixe o DocTeX gratuitamente",
    "dl.recommended": "Recomendado",
    "dl.macosDesc": "Apple Silicon (M1–M4) e Intel • macOS 11+ • 8,7 MB",
    "dl.macosCli": "Binário universal + templates ABNT/IEEE + TinyTeX • 3,5 MB",
    "dl.macosHint":
      "<strong>Primeira abertura (prévia sem certificado pago):</strong> clique com o botão direito em <code>DocTeX.app</code> → <strong>Abrir</strong> (ou permita em <em>Ajustes do Sistema → Privacidade e Segurança</em>).",
    "dl.winExe": "Instalador leve para usuário atual (sem exigir admin) • 3,0 MB",
    "dl.winOther": "Pacote corporativo Windows Installer (.msi) ou binário <code>doctex.exe</code>",
    "dl.winHint":
      "<strong>SmartScreen (prévia):</strong> na primeira execução, clique em <strong>Mais informações</strong> → <strong>Executar assim mesmo</strong>.",
    "dl.linuxDeb": "Ubuntu 24.04 / Debian x86_64 • 6,0 MB",
    "dl.linuxOther": "AppImage universal para qualquer distro Linux ou CLI <code>doctex</code>",
    "dl.cliIntro":
      "Use a CLI <code>doctex</code> no terminal ou em pipelines de CI/CD para compilar e validar documentos automaticamente:",
    "dl.copy": "Copiar comandos",
    "dl.copied": "Copiado!",
    "dl.prereq":
      '<strong>Pré-requisitos:</strong> <a href="https://pandoc.org/installing.html" target="_blank" rel="noopener noreferrer">Pandoc 3.14+</a> e um motor TeX (o próprio app instala <strong>TinyTeX-1</strong> e fontes <strong>CMU</strong> com 1 clique na aba <em>Ambiente</em>).',
    "comm.eyebrow": "Open-Source & Comunidade",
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
    "nav.how": "How it works",
    "nav.download": "Download",
    "nav.community": "Community",
    "hero.badge": "Open-Source MIT • Rust + Tauri v2",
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
    "dl.eyebrow": "Official Download",
    "dl.title": "Download DocTeX for free",
    "dl.recommended": "Recommended",
    "dl.macosDesc": "Apple Silicon (M1–M4) & Intel • macOS 11+ • 8.7 MB",
    "dl.macosCli": "Universal binary + ABNT/IEEE templates + TinyTeX script • 3.5 MB",
    "dl.macosHint":
      "<strong>First launch (unsigned preview):</strong> right-click <code>DocTeX.app</code> → <strong>Open</strong> (or allow under <em>System Settings → Privacy & Security</em>).",
    "dl.winExe": "Lightweight per-user installer (no admin required) • 3.0 MB",
    "dl.winOther": "Windows Installer (.msi) or standalone <code>doctex.exe</code> CLI",
    "dl.winHint":
      "<strong>SmartScreen (preview):</strong> on first launch, click <strong>More info</strong> → <strong>Run anyway</strong>.",
    "dl.linuxDeb": "Ubuntu 24.04 / Debian x86_64 • 6.0 MB",
    "dl.linuxOther": "Portable AppImage for any Linux distro or <code>doctex</code> CLI",
    "dl.cliIntro":
      "Use the <code>doctex</code> CLI in your terminal or CI/CD pipelines to compile and validate documents automatically:",
    "dl.copy": "Copy commands",
    "dl.copied": "Copied!",
    "dl.prereq":
      '<strong>Prerequisites:</strong> <a href="https://pandoc.org/installing.html" target="_blank" rel="noopener noreferrer">Pandoc 3.14+</a> and a TeX engine (the app installs <strong>TinyTeX-1</strong> and <strong>CMU</strong> fonts in 1 click under the <em>Environment</em> tab).',
    "comm.eyebrow": "Open-Source & Community",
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

const state = {
  lang: localStorage.getItem("doctex-lang") || (navigator.language?.toLowerCase().startsWith("pt") ? "pt" : "en"),
  os: detectOS(),
  tag: FALLBACK_VERSION,
  assets: {
    macosDmg: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.0_universal.dmg`,
    macosCli: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/doctex-cli-${FALLBACK_VERSION}-macos-universal.tar.gz`,
    winExe: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.0_x64-setup.exe`,
    winMsi: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.0_x64_en-US.msi`,
    winCli: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/doctex-cli-${FALLBACK_VERSION}-windows-x86_64.zip`,
    linuxDeb: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.0_amd64.deb`,
    linuxAppImage: `https://github.com/${REPO}/releases/download/${FALLBACK_VERSION}/DocTeX_0.1.0_amd64.AppImage`,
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

  selectPlatformTab(state.os);
  applyLanguage(state.lang);
  fetchLatestRelease();
}

init();
