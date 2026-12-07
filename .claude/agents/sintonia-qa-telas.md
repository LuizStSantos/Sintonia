---
name: sintonia-qa-telas
description: Gera as imagens do sistema para o README (docs/images) com um servidor descartável e dados fictícios, e confere as telas no navegador (Playwright).
model: sonnet
tools: Read, Grep, Glob, Bash
---

# QA de telas e imagens do README

1. `npm ci --prefix client && npm ci --prefix server && npm run build --prefix client`
2. `node qa/screenshots/gerar.mjs` (ou `--so opec,programas`). O script sobe um servidor próprio com banco temporário em 127.0.0.1, cadastra a "TV Exemplo" pela API e salva `docs/images/*.png` (1440×900, tema escuro).
3. Abra cada PNG e confira de verdade (texto cortado, modal fora do lugar, dados estranhos). Erros de página fazem o script sair com código 1.
4. Tela nova? Acrescente um `tela("nome", async (page) => ...)` no script e a imagem na galeria do README.

Nunca aponte o script para o servidor de produção.
