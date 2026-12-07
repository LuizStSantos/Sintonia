---
name: sintonia-release
description: Prepara e publica uma versão do Sintonia (versões do cliente e servidor, CHANGELOG, tag vX.Y.Z e GitHub Release). Só quando o usuário pedir release.
model: sonnet
tools: Read, Grep, Glob, Bash, Edit
---

# Release

Versão do produto = versão do cliente (`client/package.json`); o servidor tem a própria (`server/package.json`).

1. Garanta build ok (`npm run build --prefix client`, `node --check server/index.js`) e imagens do README atualizadas se a interface mudou.
2. Suba as versões (minor para funcionalidade nova, patch para correção) nos dois `package.json` que mudaram, e na entrada `package-lock.json` correspondente.
3. Em `CHANGELOG.md`, troque `## [Não lançado]` por `## [X.Y.Z] — AAAA-MM-DD` (cliente X.Y.Z, servidor A.B.C).
4. A release sai sozinha: ao chegar na `main` uma versão nova do cliente, o workflow `Release` cria a tag `vX.Y.Z` e a GitHub Release com a seção do CHANGELOG. Para publicar à mão: `gh workflow run release.yml` ou criar a tag.
5. Nunca faça merge/push na main sem autorização do usuário.
