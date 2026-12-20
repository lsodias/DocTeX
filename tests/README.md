# `tests/` — Testes, Fixtures e Regressão do DocTeX

- `fixtures/` — **Fase 1–2:** Documentos `.tex` controlados (com seus respectivos `main.pdf` de referência) para validação 1:1 (artigos científicos e relatórios corporativos).
- [`corpus/`](corpus/README.md) — **Fase 3:** Conjunto de documentos reais (artigos e relatórios) para validar fidelidade em escala.
- [`validators/`](validators/) — **Fase 3:** Validadores automatizados de conformidade OOXML/ZIP e conferência de 100% dos números de equações/figuras/tabelas/teoremas gerados contra o `.aux` oficial.
