#!/usr/bin/env bash
set -euo pipefail

# Etapa 0 — Diagnóstico de Toolchain + Smoke Tests Funcionais (macOS / Linux)
# Não valida apenas --version: executa testes reais em diretório temporário isolado.

export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:/usr/local/bin:/Library/TeX/texbin:$HOME/Library/TinyTeX/bin/universal-darwin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
FIXTURE_TEX="$ROOT_DIR/tests/fixtures/01-minimal/main.tex"

PASS=0
FAIL=0
WARN=0

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/doctex-etapa0.XXXXXX")"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT

ok() {
  printf "[OK]   %s\n" "$1"
  PASS=$((PASS + 1))
}

fail() {
  printf "[FAIL] %s\n" "$1"
  FAIL=$((FAIL + 1))
}

warn() {
  printf "[WARN] %s\n" "$1"
  WARN=$((WARN + 1))
}

check_required() {
  local name="$1"
  local bin="$2"
  local version_flag="${3:---version}"

  if command -v "$bin" >/dev/null 2>&1; then
    local resolved ver
    resolved="$(command -v "$bin")"
    ver="$("$bin" "$version_flag" 2>&1 | head -n 1 || true)"
    ok "$(printf '%-14s -> %s (%s)' "$name" "$resolved" "$ver")"
  else
    fail "$(printf '%-14s -> NÃO ENCONTRADO (%s)' "$name" "$bin")"
  fi
}

echo "=================================================================="
echo " DocTeX — Etapa 0: Validação de Toolchain + Smoke Tests Reais"
echo "=================================================================="

echo ""
echo "[1/5] Presença e versão das ferramentas obrigatórias:"
check_required "rustc" "rustc" "--version"
check_required "cargo" "cargo" "--version"
check_required "lualatex" "lualatex" "--version"
check_required "dvisvgm" "dvisvgm" "--version"
check_required "pandoc" "pandoc" "--version"
check_required "xmllint" "xmllint" "--version"
check_required "python3" "python3" "--version"

echo ""
echo "[2/5] Visualizadores no sistema (opcionais para validação manual):"
if [ -e "/Applications/Microsoft Word.app" ]; then
  ok "MS Word        -> /Applications/Microsoft Word.app"
else
  warn "MS Word        -> não encontrado (opcional)"
fi
if [ -e "/Applications/LibreOffice.app" ]; then
  ok "LibreOffice    -> /Applications/LibreOffice.app"
else
  warn "LibreOffice    -> não encontrado (opcional)"
fi

echo ""
echo "[3/5] Smoke Test Rust (compilação + linker nativo macOS + execução):"
cat > "$TMP_DIR/hello.rs" <<'EOF'
fn main() {
    println!("rust-smoke-ok:{}", 2 + 2);
}
EOF
if rustc "$TMP_DIR/hello.rs" -o "$TMP_DIR/hello_bin" >/dev/null 2>"$TMP_DIR/rustc.err"; then
  OUT="$("$TMP_DIR/hello_bin")"
  if [ "$OUT" = "rust-smoke-ok:4" ]; then
    ok "rustc compilou, linkou e executou binário nativo ($OUT)"
  else
    fail "rustc executou com saída inesperada: $OUT"
  fi
else
  fail "rustc falhou ao compilar/linkar: $(head -n 3 "$TMP_DIR/rustc.err")"
fi

echo ""
echo "[4/5] Smoke Test LuaLaTeX (--no-shell-escape) na fixture 01-minimal:"
if [ ! -f "$FIXTURE_TEX" ]; then
  fail "Fixture ausente: $FIXTURE_TEX"
else
  mkdir -p "$TMP_DIR/texbuild" "$TMP_DIR/texmf-var"
  cp "$FIXTURE_TEX" "$TMP_DIR/texbuild/main.tex"
  if (cd "$TMP_DIR/texbuild" && TEXMFVAR="$TMP_DIR/texmf-var" TEXMFCACHE="$TMP_DIR/texmf-var" lualatex --no-shell-escape -interaction=nonstopmode -halt-on-error main.tex >/dev/null 2>&1 && TEXMFVAR="$TMP_DIR/texmf-var" TEXMFCACHE="$TMP_DIR/texmf-var" lualatex --no-shell-escape -interaction=nonstopmode -halt-on-error main.tex >/dev/null 2>&1); then
    if [ -s "$TMP_DIR/texbuild/main.pdf" ] && [ -s "$TMP_DIR/texbuild/main.aux" ]; then
      ok "LuaLaTeX (2 passagens) gerou main.pdf e main.aux sem erros"
      MISSING_LABELS=()
      for lbl in sec:intro sec:math eq:gauss tab:resumo; do
        if ! grep -q "\\\\newlabel{$lbl}" "$TMP_DIR/texbuild/main.aux"; then
          MISSING_LABELS+=("$lbl")
        fi
      done
      if [ "${#MISSING_LABELS[@]}" -eq 0 ]; then
        ok "Arquivo .aux contém todos os 4 rótulos esperados (sec:intro, sec:math, eq:gauss, tab:resumo)"
      else
        fail "Rótulos ausentes no .aux: ${MISSING_LABELS[*]}"
      fi
    else
      fail "LuaLaTeX não produziu main.pdf ou main.aux válidos"
    fi
  else
    fail "LuaLaTeX falhou ao compilar $FIXTURE_TEX"
  fi
fi

echo ""
echo "[5/5] Smoke Test Pandoc JSON AST + Validador xmllint (positivo e negativo):"
if pandoc -f latex -t json "$FIXTURE_TEX" > "$TMP_DIR/ast.json" 2>"$TMP_DIR/pandoc.err"; then
  if python3 -c 'import json, sys; d = json.load(open(sys.argv[1])); assert "pandoc-api-version" in d and len(d.get("blocks", [])) > 0' "$TMP_DIR/ast.json"; then
    BLOCKS_COUNT="$(python3 -c 'import json, sys; print(len(json.load(open(sys.argv[1]))["blocks"]))' "$TMP_DIR/ast.json")"
    ok "Pandoc gerou AST JSON válido com $BLOCKS_COUNT blocos na raiz"
  else
    fail "Pandoc gerou JSON sem estrutura esperada"
  fi
else
  fail "Pandoc falhou ao analisar fixture: $(head -n 3 "$TMP_DIR/pandoc.err")"
fi

cat > "$TMP_DIR/valid.xml" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <m:r><m:t>E=mc^2</m:t></m:r>
</m:oMath>
EOF
cat > "$TMP_DIR/invalid.xml" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <m:r><m:t>unclosed</m:r>
</m:oMath>
EOF
if xmllint --noout "$TMP_DIR/valid.xml" >/dev/null 2>&1 && ! xmllint --noout "$TMP_DIR/invalid.xml" >/dev/null 2>&1; then
  ok "xmllint aceitou XML/OMML válido e rejeitou XML corrompido"
else
  fail "xmllint não passou nos testes positivo/negativo"
fi

echo ""
echo "=================================================================="
echo " Resumo: OK=$PASS | FAIL=$FAIL | WARN=$WARN"
echo "=================================================================="

if [ "$FAIL" -gt 0 ]; then
  echo "GATE ETAPA 0: FALHOU ($FAIL falha(s))."
  exit 1
fi

echo "GATE ETAPA 0: APROVADO (toolchain + smoke tests funcionais)!"
exit 0
