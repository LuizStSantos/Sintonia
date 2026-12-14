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
  pacotes prontos para abrir; soak curto com MediaMTX.
- **App com janela** (`Sintonia Social`, egui) para Windows, macOS e Linux.
  Abre com dois cliques, já sobe a API do encoder e os agentes, e guarda a
  configuração e o banco na pasta do usuário. Usa a marca padrão do Sintonia
  ("Sintonia" em Space Grotesk com "Social" embaixo, igual ao Teleprompter e
  ao Stream) e frases simples ("Entrar no ar", "Encerrar"). Há três modelos de
  tela em avaliação (Lista simples, Passo a passo e Estúdio), trocados pela
  faixa "Prévia".
- Pacotes no CI: Windows `.zip` com `Sintonia Social.exe` (ícone embutido),
  macOS `Sintonia Social.app` universal (Apple Silicon + Intel) e Linux
  `.tar.gz` com `.desktop` e `instalar.sh` (x64 e arm64).

### Alterado
- O servidor sem janela virou o executável `sintonia-social-servidor`. O
  `cargo run` sem `--bin` agora abre o app com janela.

### Corrigido
- O soak curto podia falhar no preparo, porque o login simulado recebia uma
  falha injetada. As falhas agora só começam depois que as contas estão
  conectadas.
