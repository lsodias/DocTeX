const tauri = window.__TAURI__;
const invoke = tauri?.core?.invoke;
const listen = tauri?.event?.listen;
const dialog = tauri?.dialog;

const state = {
  compiling: false,
  lastOutcome: null,
  diagnostics: [],
  diagFilter: "all",
  selectedSourceFile: null,
  currentMode: "faithful",
  bootstrapAttempted: false,
  bootstrapping: false,
  lastEnv: null,
};

const $ = (id) => document.getElementById(id);

function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function escapeHtml(text) {
  return String(text ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function switchTab(name) {
  document.querySelectorAll(".tab").forEach((btn) => {
    const active = btn.dataset.tab === name;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
  document.querySelectorAll(".tab-panel").forEach((panel) => {
    panel.classList.toggle("active", panel.id === `tab-${name}`);
  });
}

function resetStages() {
  $("total-time-badge").textContent = "Em execução...";
  $("total-time-badge").className = "badge warn";
  document.querySelectorAll("#stages-list .stage").forEach((li) => {
    li.className = "stage idle";
    li.querySelector(".stage-time").textContent = "—";
  });
}

function applyStageEvent(ev) {
  const item = document.querySelector(`#stages-list .stage[data-stage="${ev.stage}"]`);
  if (!item) return;
  item.className = `stage ${ev.status}`;
  item.querySelector(".stage-msg").textContent = ev.message;
  if (ev.elapsed_ms !== null && ev.elapsed_ms !== undefined) {
    item.querySelector(".stage-time").textContent = `${ev.elapsed_ms} ms`;
  }
}

async function resolveInputPath(rawPath) {
  if (!invoke || !rawPath) return;
  try {
    const res = await invoke("resolve_project", { path: rawPath });
    $("input-tex-path").value = res.selected_tex;
    $("input-output-path").value = res.suggested_output_docx;
    $("compile-status-text").textContent = res.is_directory
      ? `Projeto detectado (${res.candidate_tex_files.length} arquivo(s) .tex).`
      : "Arquivo .tex pronto para compilação.";

    const select = $("select-candidate");
    if (res.candidate_tex_files.length > 1) {
      select.innerHTML = res.candidate_tex_files
        .map(
          (p) =>
            `<option value="${escapeHtml(p)}"${p === res.selected_tex ? " selected" : ""}>${escapeHtml(p)}</option>`
        )
        .join("");
      $("candidates-wrap").classList.remove("hidden");
    } else {
      $("candidates-wrap").classList.add("hidden");
    }
  } catch (err) {
    $("compile-status-text").textContent = `Erro ao selecionar entrada: ${err}`;
  }
}

async function runCompilation() {
  if (!invoke || state.compiling) return;
  const texPath = $("input-tex-path").value.trim();
  if (!texPath) {
    $("compile-status-text").textContent = "Selecione um arquivo .tex ou pasta antes de compilar.";
    return;
  }

  state.compiling = true;
  $("btn-compile").disabled = true;
  $("compile-status-text").textContent = "Compilando documento...";
  $("result-card").classList.add("hidden");
  resetStages();

  const request = {
    tex_path: texPath,
    output_path: $("input-output-path").value.trim() || null,
    mode: state.currentMode,
    template_path:
      state.currentMode === "custom-template"
        ? $("input-template-path").value.trim() || null
        : null,
    run_tex_engine: $("opt-run-tex").checked,
    install_missing_packages: $("opt-run-tex").checked && $("opt-install-pkgs").checked,
    save_report_json: $("opt-save-report").checked,
  };

  try {
    const outcome = await invoke("compile_document", { request });
    state.lastOutcome = outcome;
    state.diagnostics = outcome.diagnostics || [];
    renderOutcome(outcome);
    renderDiagnostics();
    $("compile-status-text").textContent = outcome.ok
      ? "Compilação concluída com sucesso."
      : `Compilação concluída com falha OPC: ${outcome.opc_error || "verifique diagnósticos"}`;
  } catch (err) {
    $("total-time-badge").textContent = "Falha";
    $("total-time-badge").className = "badge err";
    $("compile-status-text").textContent = `Falha na compilação: ${err}`;
  } finally {
    state.compiling = false;
    $("btn-compile").disabled = false;
  }
}

function renderOutcome(outcome) {
  $("result-card").classList.remove("hidden");
  $("total-time-badge").textContent = `${outcome.timings_ms.total} ms`;
  $("total-time-badge").className = outcome.ok ? "badge ok" : "badge err";

  const opcBadge = $("opc-badge");
  opcBadge.textContent = outcome.opc_valid ? "OPC Tier 0 Válido" : "Falha OPC Tier 0";
  opcBadge.className = outcome.opc_valid ? "badge ok" : "badge err";

  $("m-blocks").textContent = String(outcome.metrics.blocks);
  $("m-equations").textContent = String(outcome.metrics.equations);
  $("m-labels").textContent = String(outcome.metrics.labels);
  $("m-figures").textContent = String(outcome.metrics.figures);
  $("m-bytes").textContent = formatBytes(outcome.bytes);

  const lines = [`DOCX: ${outcome.output_docx}`];
  if (outcome.report_path) lines.push(`Relatório v2: ${outcome.report_path}`);
  if (outcome.sibling_pdf) lines.push(`PDF de referência: ${outcome.sibling_pdf}`);
  $("result-paths").textContent = lines.join("  |  ");

  $("btn-open-pdf").classList.toggle("hidden", !outcome.sibling_pdf);
}

function renderDiagnostics() {
  const list = $("diag-list");
  const count = state.diagnostics.length;
  const badge = $("diag-badge");
  badge.textContent = String(count);
  const hasErrors = state.diagnostics.some((d) => d.severity === "error");
  const hasWarnings = state.diagnostics.some((d) => d.severity === "warning");
  badge.className = `badge ${hasErrors ? "err" : hasWarnings ? "warn" : "neutral"}`;

  const filtered = state.diagnostics.filter(
    (d) => state.diagFilter === "all" || d.severity === state.diagFilter
  );

  if (filtered.length === 0) {
    list.innerHTML = `<p class="empty-state">Nenhum diagnóstico para o filtro selecionado.</p>`;
    return;
  }

  list.innerHTML = filtered
    .map((diag, idx) => {
      const sevClass =
        diag.severity === "error" ? "err" : diag.severity === "warning" ? "warn" : "neutral";
      const loc = diag.file
        ? `${diag.file}${diag.line ? `:${diag.line}` : ""}${diag.column ? `:${diag.column}` : ""}`
        : "Sem linha específica";
      return `
        <button class="diag-item" data-index="${idx}" type="button">
          <div class="diag-top">
            <span class="badge ${sevClass}">${escapeHtml(diag.severity.toUpperCase())}</span>
            <span class="diag-code">${escapeHtml(diag.code)}</span>
            <span class="diag-loc">${escapeHtml(loc)}</span>
          </div>
          <p class="diag-msg">${escapeHtml(diag.message)}</p>
          <p class="diag-suggestion">Sugestão: ${escapeHtml(diag.suggestion)}</p>
        </button>
      `;
    })
    .join("");

  list.querySelectorAll(".diag-item").forEach((btn) => {
    btn.addEventListener("click", async () => {
      list.querySelectorAll(".diag-item").forEach((el) => el.classList.remove("selected"));
      btn.classList.add("selected");
      const diag = filtered[Number(btn.dataset.index)];
      await loadSnippet(diag);
    });
  });
}

async function loadSnippet(diag) {
  if (!diag?.file || !invoke) {
    $("snippet-file").textContent = "Este diagnóstico não possui arquivo de origem associado.";
    $("snippet-view").innerHTML = `<p class="empty-state">Sem trecho localizável.</p>`;
    $("btn-open-source-file").classList.add("hidden");
    return;
  }

  state.selectedSourceFile = diag.file;
  $("snippet-file").textContent = `${diag.file}${diag.line ? ` (linha ${diag.line})` : ""}`;
  $("btn-open-source-file").classList.remove("hidden");

  try {
    const snippet = await invoke("inspect_source_snippet", {
      file: diag.file,
      line: diag.line || 1,
      contextLines: 6,
    });
    $("snippet-view").innerHTML = snippet.lines
      .map(
        (ln) => `
          <div class="snippet-line${ln.highlighted ? " highlighted" : ""}">
            <span class="snippet-ln">${ln.number}</span>
            <span>${escapeHtml(ln.text)}</span>
          </div>
        `
      )
      .join("");
  } catch (err) {
    $("snippet-view").innerHTML = `<p class="empty-state">Não foi possível ler o trecho: ${escapeHtml(err)}</p>`;
  }
}

async function runOfflineBootstrap(autoTriggered = false) {
  if (!invoke || state.bootstrapping) return;
  state.bootstrapping = true;
  state.bootstrapAttempted = true;

  const banner = $("bootstrap-banner");
  const title = $("bootstrap-title");
  const msg = $("bootstrap-msg");
  const retryBtn = $("btn-bootstrap-retry");
  const dismissBtn = $("btn-bootstrap-dismiss");

  banner.className = "bootstrap-banner";
  banner.classList.remove("hidden");
  retryBtn.classList.add("hidden");
  dismissBtn.classList.add("hidden");
  title.textContent = autoTriggered
    ? "Primeira execução: preparando ambiente integrado (100% offline)..."
    : "Preparando ambiente integrado do DocTeX (100% offline)...";
  msg.textContent =
    "Extraindo motor LaTeX (TinyTeX) e instalando fontes CMU embutidas. Isso leva apenas alguns segundos.";

  try {
    const res = await invoke("prepare_bundled_environment");
    applyEnvironmentStatus(res.environment);
    if (res.ok) {
      banner.className = "bootstrap-banner ok";
      title.textContent = "Ambiente integrado pronto para uso!";
      msg.textContent = res.messages.join(" • ");
      dismissBtn.classList.remove("hidden");
    } else {
      banner.className = "bootstrap-banner err";
      title.textContent = "A preparação automática encontrou um aviso";
      msg.textContent = res.messages.join(" • ");
      retryBtn.classList.remove("hidden");
      dismissBtn.classList.remove("hidden");
    }
  } catch (err) {
    banner.className = "bootstrap-banner err";
    title.textContent = "Erro ao preparar ambiente integrado";
    msg.textContent = String(err);
    retryBtn.classList.remove("hidden");
    dismissBtn.classList.remove("hidden");
  } finally {
    state.bootstrapping = false;
  }
}

function applyEnvironmentStatus(env) {
  state.lastEnv = env;
  const pill = $("env-pill");
  pill.className = `env-pill ${env.ready ? "ready" : "warn"}`;
  $("env-pill-text").textContent = env.ready
    ? `Ambiente pronto (${env.distribution || "TeX"})`
    : "Configurar ambiente";

  const bundledTags = [];
  if (env.bundled_pandoc) bundledTags.push("Pandoc embutido");
  if (env.bundled_tinytex) bundledTags.push("TinyTeX offline");
  if (env.bundled_fonts) bundledTags.push("Fontes CMU embutidas");
  const bundleSuffix = bundledTags.length ? ` • Pacote: ${bundledTags.join(", ")}` : "";

  $("env-summary").textContent = `Sistema: ${env.os} • Distribuição TeX ativa: ${
    env.distribution || "não encontrada"
  }${bundleSuffix}`;

  $("env-tools-body").innerHTML = env.tools
    .map((tool) => {
      const isBundledPandoc = tool.name === "pandoc" && env.bundled_pandoc && tool.found;
      const statusLabel = isBundledPandoc
        ? "OK (embutido)"
        : tool.found
          ? "OK"
          : tool.required
            ? "Ausente"
            : "Indisponível";
      return `
          <tr>
            <td><code>${escapeHtml(tool.name)}</code></td>
            <td>${tool.required ? "Obrigatória" : "Opcional"}</td>
            <td>
              <span class="badge ${tool.found ? "ok" : tool.required ? "err" : "neutral"}">
                ${statusLabel}
              </span>
            </td>
            <td class="mono-path">${escapeHtml(tool.path || "—")}</td>
          </tr>
        `;
    })
    .join("");

  const cmu = env.cmu_fonts;
  $("cmu-status").textContent = cmu.ready
    ? `Prontas: ${cmu.installed_count}/${cmu.total_count} fontes instaladas em ${cmu.fonts_dir}`
    : `Instaladas: ${cmu.installed_count}/${cmu.total_count} (${cmu.missing_files.length} pendentes) • Pasta: ${
        cmu.fonts_dir || "não detectada"
      }`;

  const offlineBtn = $("btn-bootstrap-offline");
  if (offlineBtn) {
    offlineBtn.classList.toggle("hidden", !env.needs_offline_bootstrap);
  }
  const tinyBtn = $("btn-tinytex-install");
  if (tinyBtn) {
    tinyBtn.textContent = env.bundled_tinytex
      ? "Instalar TinyTeX (offline embutido)"
      : "Instalar TinyTeX";
  }
}

async function refreshEnvironment() {
  if (!invoke) return;
  try {
    const env = await invoke("get_environment_status");
    applyEnvironmentStatus(env);
    if (env.needs_offline_bootstrap && !state.bootstrapAttempted) {
      await runOfflineBootstrap(true);
    }
  } catch (err) {
    $("env-pill-text").textContent = "Erro ao verificar";
    $("env-summary").textContent = `Erro ao consultar ambiente: ${err}`;
  }
}

function bindEvents() {
  document.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });
  $("env-pill").addEventListener("click", () => switchTab("environment"));
  $("btn-report-issue")?.addEventListener("click", async () => {
    const issueUrl = "https://github.com/lsodias/DocTeX/issues/new/choose";
    if (invoke) {
      try {
        await invoke("open_issue_tracker");
        return;
      } catch {
        // Fallback para navegador padrão caso falhe via plugin
      }
    }
    window.open(issueUrl, "_blank", "noopener,noreferrer");
  });

  document.querySelectorAll("#mode-grid .mode-card").forEach((card) => {
    card.addEventListener("click", () => {
      const radio = card.querySelector("input");
      radio.checked = true;
      state.currentMode = radio.value;
      document
        .querySelectorAll("#mode-grid .mode-card")
        .forEach((c) => c.classList.toggle("selected", c === card));
      $("template-wrap").classList.toggle("hidden", state.currentMode !== "custom-template");
    });
  });

  $("opt-run-tex").addEventListener("change", (ev) => {
    const enabled = ev.target.checked;
    $("opt-install-pkgs").disabled = !enabled;
    if (!enabled) $("opt-install-pkgs").checked = false;
  });

  $("select-candidate").addEventListener("change", (ev) => {
    const chosen = ev.target.value;
    $("input-tex-path").value = chosen;
    $("input-output-path").value = chosen.replace(/\.tex$/i, ".docx");
  });

  $("btn-pick-tex").addEventListener("click", async () => {
    if (!dialog) return;
    const selected = await dialog.open({
      multiple: false,
      directory: false,
      filters: [{ name: "Documentos LaTeX", extensions: ["tex"] }],
    });
    if (typeof selected === "string") await resolveInputPath(selected);
  });

  $("btn-pick-dir").addEventListener("click", async () => {
    if (!dialog) return;
    const selected = await dialog.open({ multiple: false, directory: true });
    if (typeof selected === "string") await resolveInputPath(selected);
  });

  $("btn-pick-output").addEventListener("click", async () => {
    if (!dialog) return;
    const selected = await dialog.save({
      defaultPath: $("input-output-path").value || "documento.docx",
      filters: [{ name: "Microsoft Word", extensions: ["docx"] }],
    });
    if (typeof selected === "string") $("input-output-path").value = selected;
  });

  $("btn-pick-template").addEventListener("click", async () => {
    if (!dialog) return;
    const selected = await dialog.open({
      multiple: false,
      directory: false,
      filters: [{ name: "Modelo Word", extensions: ["docx"] }],
    });
    if (typeof selected === "string") $("input-template-path").value = selected;
  });

  $("btn-compile").addEventListener("click", runCompilation);

  $("btn-open-docx").addEventListener("click", async () => {
    if (state.lastOutcome?.output_docx && invoke) {
      await invoke("open_local_path", { path: state.lastOutcome.output_docx });
    }
  });

  $("btn-open-pdf").addEventListener("click", async () => {
    if (state.lastOutcome?.sibling_pdf && invoke) {
      await invoke("open_local_path", { path: state.lastOutcome.sibling_pdf });
    }
  });

  $("btn-open-folder").addEventListener("click", async () => {
    if (!state.lastOutcome?.output_docx || !invoke) return;
    const dir = state.lastOutcome.output_docx.replace(/[/\\][^/\\]+$/, "");
    await invoke("open_local_path", { path: dir });
  });

  $("btn-goto-diags").addEventListener("click", () => switchTab("diagnostics"));

  $("btn-open-source-file").addEventListener("click", async () => {
    if (state.selectedSourceFile && invoke) {
      await invoke("open_local_path", { path: state.selectedSourceFile });
    }
  });

  document.querySelectorAll("#diag-filters .chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      state.diagFilter = chip.dataset.filter;
      document
        .querySelectorAll("#diag-filters .chip")
        .forEach((c) => c.classList.toggle("active", c === chip));
      renderDiagnostics();
    });
  });

  $("btn-refresh-env").addEventListener("click", refreshEnvironment);
  $("btn-bootstrap-offline")?.addEventListener("click", () => runOfflineBootstrap(false));
  $("btn-bootstrap-retry")?.addEventListener("click", () => runOfflineBootstrap(false));
  $("btn-bootstrap-dismiss")?.addEventListener("click", () => {
    $("bootstrap-banner")?.classList.add("hidden");
  });

  $("btn-install-cmu").addEventListener("click", async () => {
    if (!invoke) return;
    const out = $("cmu-output");
    out.classList.remove("hidden");
    out.textContent = "Instalando e normalizando fontes CMU para o Microsoft Word...";
    try {
      const report = await invoke("install_cmu_fonts");
      out.textContent = [
        `Instaladas: ${report.installed.length} fonte(s) em ${report.fonts_dir}`,
        report.missing.length ? `Ausentes no TeX Live: ${report.missing.join(", ")}` : null,
        report.failed.length ? `Falhas: ${report.failed.join("; ")}` : null,
        report.hint,
      ]
        .filter(Boolean)
        .join("\n");
      await refreshEnvironment();
    } catch (err) {
      out.textContent = `Falha na instalação das fontes CMU: ${err}`;
    }
  });

  $("btn-tinytex-plan").addEventListener("click", async () => {
    if (!invoke) return;
    const out = $("tinytex-output");
    out.classList.remove("hidden");
    out.textContent = "Consultando plano TinyTeX (--dry-run)...";
    try {
      const plan = await invoke("get_tinytex_plan_cmd");
      out.textContent = [
        `URL oficial: ${plan.download_url}`,
        `SHA-256:     ${plan.sha256}`,
        `Destino:     ${plan.destination}`,
        `Script:      ${plan.script_path}`,
      ].join("\n");
    } catch (err) {
      out.textContent = `Não foi possível consultar o plano: ${err}`;
    }
  });

  $("btn-tinytex-install").addEventListener("click", async () => {
    if (!invoke) return;
    const isOffline = Boolean(state.lastEnv?.bundled_tinytex);
    const promptText = isOffline
      ? "Deseja extrair o TinyTeX embutido (100% offline, sem download e sem sudo) para o seu diretório pessoal?"
      : "Deseja baixar e instalar o TinyTeX-1 no seu diretório pessoal (sem sudo, com verificação SHA-256)?";
    const confirmed = window.confirm(promptText);
    if (!confirmed) return;

    const out = $("tinytex-output");
    out.classList.remove("hidden");
    out.textContent = isOffline
      ? "Extraindo TinyTeX embutido (100% offline)..."
      : "Baixando e verificando TinyTeX-1 (pode levar alguns minutos)...";
    $("btn-tinytex-install").disabled = true;
    try {
      const res = await invoke("install_tinytex");
      out.textContent = [
        res.ok ? "TinyTeX instalado com sucesso." : "Falha na instalação do TinyTeX.",
        res.stdout,
        res.stderr,
      ]
        .filter(Boolean)
        .join("\n\n");
      await refreshEnvironment();
    } catch (err) {
      out.textContent = `Erro ao instalar TinyTeX: ${err}`;
    } finally {
      $("btn-tinytex-install").disabled = false;
    }
  });

  // Feedback visual para drag-and-drop na janela
  const dropzone = $("dropzone");
  ["dragenter", "dragover"].forEach((evName) => {
    window.addEventListener(evName, (ev) => {
      ev.preventDefault();
      dropzone.classList.add("dragover");
    });
  });
  ["dragleave", "drop"].forEach((evName) => {
    window.addEventListener(evName, (ev) => {
      ev.preventDefault();
      dropzone.classList.remove("dragover");
    });
  });
}

async function init() {
  bindEvents();
  if (listen) {
    await listen("doctex://compile-progress", (event) => {
      applyStageEvent(event.payload);
    });
    await listen("doctex://file-drop", async (event) => {
      const paths = event.payload;
      if (Array.isArray(paths) && paths.length > 0) {
        await resolveInputPath(paths[0]);
      }
    });
  }
  await refreshEnvironment();
}

init();
