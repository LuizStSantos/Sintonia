# Changelog — Sintonia Social

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).

## [Não lançado]

### Adicionado
- Primeira versão (0.1.0). É um projeto Rust (axum, tokio, reqwest/rustls,
  sqlx/SQLite) que roda em Windows, macOS e Linux.
- Login salvo: YouTube (OAuth 2.0 com refresh automático) e Facebook (token de
  longa duração → Page Access Token).
- Lives com título, descrição, horário e liberação automática (`auto_publish`)
  ou manual (`go-live`), além de encerramento (`end`).
- Stream fixo e reutilizável no YouTube. Live do Facebook pela Live Video API.
  Destino opcional do Instagram, que exige conta profissional com Live liberada.
- `GET /api/encoder/active-targets` (com `X-API-Key`) para o software estilo vMix.
- Agentes `AuthTokenAgent`, `StreamMetadataAgent` e `SchedulerGoLiveAgent`.
- `SoakTestAgent` (feature `soak`) com MediaMTX, ffmpeg, injeção de falhas e
  latência, métricas p50/p95/p99, memória/CPU e relatório.
- Painel web com a identidade visual do Sintonia (tema escuro e claro).
- CI no GitHub Actions: Rust + Node.js 24; testes em Linux, Windows e macOS;
  binários de release; soak curto com MediaMTX.
