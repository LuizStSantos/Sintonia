# Sintonia Social

O Sintonia Social controla as transmissões ao vivo (Multi-Stream Control Plane
+ Encoder Target API) do ecossistema Sintonia. É feito em Rust, para uso
próprio (single-tenant), e roda em **Windows, macOS e Linux** como um único
executável que já traz o painel web e o banco SQLite.

O fluxo é este: você digita o título e a descrição, o login do YouTube e do
Facebook fica salvo, você libera a transmissão no horário ou por API, e o
software estilo vMix consulta sozinho a URL e a Stream Key em
`GET /api/encoder/active-targets`.

![Lives (tema escuro)](docs/images/painel-lives-escuro.png)
![Contas (tema claro)](docs/images/painel-contas-claro.png)

A identidade visual é a mesma do Sintonia, do Sintonia Stream e do Sintonia
Teleprompter. O levantamento está em [docs/IDENTIDADE-VISUAL.md](docs/IDENTIDADE-VISUAL.md).

## Plataformas

| Plataforma | Como funciona |
| --- | --- |
| **YouTube** (Data API v3) | Login OAuth 2.0 com `access_token`, `refresh_token` e `expires_at` salvos e renovados automaticamente. Usa **um `liveStream` fixo e reutilizável** (a mesma URL e chave em todas as lives). Para cada live faz `liveBroadcasts.insert` (título, descrição, horário) e `bind`. A liberação é `transition → live` e o encerramento, `complete`. |
| **Facebook** (Live Video API) | Login → token de longa duração → **Page Access Token** salvo. Cria o `live_video` na página e separa o `secure_stream_url` em servidor e chave. Liberação: `LIVE_NOW`. Encerramento: `end_live_video`. |
| **Instagram** (opcional) | Não existe API pública para criar a live: a URL e a Stream Key vêm do **Instagram Live Producer**. **Pré-requisito obrigatório:** conta **profissional** (Criador de Conteúdo ou Comercial) **com a função de Live liberada**. O sistema exige essa confirmação na aba Contas, valida a URL `rtmps://` e recusa o destino sem isso. Quem libera a live do Instagram é o operador, no próprio Live Producer. |

## Agentes

| Agente | Arquivo | Papel |
| --- | --- | --- |
| `StreamMetadataAgent` | `src/agents/stream_metadata.rs` | cria e atualiza lives, cuida do stream fixo do YouTube, cria a live do Facebook e valida o Instagram |
| `SchedulerGoLiveAgent` | `src/agents/scheduler_golive.rs` | libera no horário (`auto_publish`) ou por comando, insiste enquanto o YouTube espera o sinal e encerra |
| `AuthTokenAgent` | `src/agents/auth_token.rs` | mantém o login salvo e renova os tokens antes de vencerem |
| `TestRunnerAgent` | `tests/` + testes de unidade + `web/tests` | suíte rodada pelo GitHub Actions (Rust + Node.js 24) |
| `SoakTestAgent` | `src/soak/` (feature `soak`) | teste de longa duração com **MediaMTX** como alvo de ingestão |

As chamadas externas usam o simulador `src/simulador.rs`, que imita o Google, o
YouTube e a Meta, nos testes e no soak. Ele também aceita injeção de falhas e
de latência. Nunca é usado em produção.

## Estrutura

```
sintonia-social/
├── Cargo.toml / Cargo.lock / rust-toolchain.toml (Rust 1.97, edição 2024)
├── .env.example
├── migrations/001_init.sql      tokens, stream fixo, Instagram, lives, destinos, eventos, soak
├── src/
│   ├── main.rs                  CLI: servir | gerar-chaves | simulador | soak
│   ├── lib.rs  config.rs  db.rs  error.rs  models.rs  repo.rs  state.rs  util.rs
│   ├── agents/                  AuthToken, StreamMetadata, SchedulerGoLive
│   ├── api/                     rotas REST + painel embutido
│   ├── platforms/               google.rs, youtube.rs, facebook.rs, instagram.rs
│   ├── simulador.rs             APIs falsas (testes e soak)
│   └── soak/                    SoakTestAgent, métricas, cliente do MediaMTX
├── web/                         painel (HTML/CSS/JS sem build) + testes Node.js 24
├── tests/                       integração (api.rs) e soak curto (soak_curto.rs)
├── soak/                        mediamtx.yml + scripts (SÓ para o soak)
├── docs/                        API.md, IDENTIDADE-VISUAL.md, images/
└── .github/workflows/           ci.yml, soak.yml
```

## Rodar

É preciso ter o Rust (via [rustup](https://rustup.rs); a versão vem do `rust-toolchain.toml`).
Nada mais precisa ser instalado: o SQLite e o TLS (rustls) vêm compilados junto.

```bash
cp .env.example .env
```

```bash
cargo run --release -- gerar-chaves
```

Cole o `ADMIN_TOKEN` e a `ENCODER_API_KEY` gerados no `.env`, preencha as
credenciais do Google e da Meta e suba o servidor:

```bash
cargo run --release
```

Abra o painel em `http://127.0.0.1:8787`, entre com o `ADMIN_TOKEN` e conecte
as contas na aba **Contas**.

O executável fica em `target/release/sintonia-social` (`.exe` no Windows). O CI
publica os binários de Linux (x64/arm64), Windows (x64) e macOS (Apple
Silicon/Intel) como artefatos.

### Testar o painel sem contas reais

```bash
cargo run -- simulador --porta 8790
```

O comando imprime as variáveis que apontam o servidor para as plataformas
simuladas.

## Usar pela API (`curl`)

```bash
export B=http://127.0.0.1:8787 ADMIN_TOKEN=... ENCODER_API_KEY=...
```

```bash
curl -s -X POST "$B/api/lives" -H "Authorization: Bearer $ADMIN_TOKEN" -H "Content-Type: application/json" \
  -d '{"title":"Jornal do Meio-Dia","description":"Edição de hoje","scheduled_at":"2026-12-14T15:00:00Z","auto_publish":true}'
```

```bash
curl -s -X POST "$B/api/lives/<id>/go-live" -H "Authorization: Bearer $ADMIN_TOKEN"
```

```bash
curl -s -X POST "$B/api/lives/<id>/end" -H "Authorization: Bearer $ADMIN_TOKEN"
```

```bash
curl -s "$B/api/encoder/active-targets" -H "X-API-Key: $ENCODER_API_KEY"
```

```bash
curl -s "$B/health"
```

```bash
curl -s "$B/api/soak/status" -H "Authorization: Bearer $ADMIN_TOKEN"
```

A referência completa está em [docs/API.md](docs/API.md).

## Testes

```bash
cargo test
```

```bash
cargo test --all-features
```

```bash
npm test --prefix web
```

```bash
npm run verificar --prefix web
```

- `cargo test` roda os testes de unidade e de integração.
- `cargo test --all-features` inclui também o soak curto, sem MediaMTX.
- `npm test --prefix web` roda a lógica do painel (Node.js 24).
- `npm run verificar --prefix web` confere que as cores estão só em variáveis
  CSS e que o painel só chama rotas que existem.

## Teste soak (com MediaMTX)

O MediaMTX é usado **apenas no soak**, como alvo de ingestão. A produção não
depende dele.

```bash
./soak/mediamtx.sh
```

No Windows (PowerShell), use `.\soak\mediamtx.ps1`. Depois rode o soak:

```bash
cargo run --release --features soak -- soak --minutos 60 --ffmpeg
```

O soak sobe a API e os agentes num banco descartável (`soak-saida/soak.db`),
com as plataformas simuladas apontando para o MediaMTX, e repete em paralelo:

- criar → preparar → liberar (manual ou no horário) → publicar com ffmpeg →
  conferir o caminho no MediaMTX → encerrar;
- consultar `active-targets` sem parar;
- renovar tokens (tokens de 30 s);
- injetar falhas (`--taxa-falha`) e rajadas de latência;
- derrubar conexões RTMP no MediaMTX.

A cada `--intervalo` ele grava p50/p95/p99, sucesso e erro, ciclos e memória/CPU
em `soak_metrics`. No fim gera `soak-saida/relatorio.md` e `.json` e termina
com código ≠ 0 se reprovar. O que reprova: erro inesperado acima de 0,1%,
memória crescendo mais de 100% (e mais de 64 MB), MediaMTX fora do ar ou `/health` falhando.

No GitHub Actions, o `ci.yml` roda um soak de 3 minutos a cada push. O
`soak.yml` roda o longo (padrão de 60 min) todo domingo ou sob demanda, em
Linux ou nos três sistemas.

## Segurança

- Os tokens e as Stream Keys ficam no SQLite local, sem criptografia, porque é
  uso próprio. Proteja o arquivo do banco e não exponha a porta na internet sem
  HTTPS (use um proxy reverso).
- As chaves são comparadas em tempo constante. O painel mostra as Stream Keys
  mascaradas; completas, só na rota do encoder.
- O OAuth usa `state` de uso único, que vale 15 minutos.
