# Sintonia Social

O Sintonia Social controla as transmissões ao vivo (Multi-Stream Control Plane
+ Encoder Target API) do ecossistema Sintonia. É feito em Rust, para uso
próprio (single-tenant), e roda em **Windows, macOS e Linux**. São dois
executáveis:

- **`Sintonia Social`** (`sintonia-social`): o app com janela. Dois cliques e
  abre, sem instalar nada. Ele já sobe a API do encoder e os agentes; fechou a
  janela, tudo para.
- **`sintonia-social-servidor`**: sem janela, para rodar num servidor. Traz o
  painel web, o simulador e o soak.

O fluxo é este: você digita o título e a descrição, o login do YouTube e do
Facebook fica salvo, você libera a transmissão no horário ou por API, e o
software estilo vMix consulta sozinho a URL e a Stream Key em
`GET /api/encoder/active-targets`.

### App com janela: passo a passo

O app usa a marca padrão do Sintonia, igual ao Teleprompter e ao Stream:
"Sintonia" em Space Grotesk e "Social" embaixo. A tela tem três passos
numerados: **1 Conectar contas**, **2 Criar a live**, **3 Entrar no ar**.

| 2. Criar a live (toda semana) | 3. Entrar no ar |
| --- | --- |
| ![Passo 2: criar a live, toda semana](docs/images/app-passo-2-toda-semana.png) | ![Passo 3: no ar](docs/images/app-passo-3-no-ar.png) |

![Passo 3: programas semanais](docs/images/app-passo-3-toda-semana.png)

- **Quando?** Agora (você aperta Entrar no ar), num dia e hora marcados, ou
  **toda semana** (ex.: seg a sex às 12:00). O programa semanal cria sozinho
  cada live um dia antes (`RECORRENCIA_ANTECEDENCIA_HORAS`, padrão 24) com o
  nome e a descrição padrão. No dia, é só apertar **Editar** na live para
  trocar o título e a descrição daquela edição. Programa dá para **Editar**,
  **Pausar** e **Apagar**.
- **Usar de novo:** nas lives encerradas, copia nome, descrição, redes e
  visibilidade para uma live nova.
- **Visibilidade no YouTube:** Pública (padrão), Não listada ou Privada. Na
  hora de entrar no ar o app **reaplica essa visibilidade** antes de ligar a
  transmissão. Assim a live não fica privada mesmo que o YouTube Studio a
  tenha deixado assim (ex.: "deixar privado ao terminar").
- **Instagram:** o app não pode apertar "Transmitir ao vivo" (veja por quê em
  [Plataformas](#plataformas)), mas deixa o clique rápido:
  - **Janela própria do Instagram:** o botão "Abrir o Instagram" abre o
    Chrome ou o Edge já instalado, numa janela só do Sintonia Social (perfil
    separado em `navegador-instagram/`, na pasta de dados). Você entra uma vez
    e o login fica salvo nessa janela. O app só abre a janela; nada é clicado
    sozinho. Sem Chrome/Edge, abre no navegador padrão. Para escolher outro
    navegador (Chromium/Brave), use `NAVEGADOR_INSTAGRAM` em Ajustes.
  - **Colar URL e chave juntas:** cole as duas de uma vez (ou a URL completa
    com a chave no fim) no primeiro campo; o app separa sozinho.
  - **Aviso no topo**, em qualquer passo: 15 minutos antes de uma live com
    Instagram e, quando ela entra no ar, "falta apertar Transmitir ao vivo".
    A janela pisca na barra de tarefas (Dock no macOS). "Já apertei" tira o
    aviso.

### Painel web (servidor)

![Lives (tema escuro)](docs/images/painel-lives-escuro.png)
![Contas (tema claro)](docs/images/painel-contas-claro.png)

A identidade visual segue o Sintonia, o Sintonia Stream e o Sintonia
Teleprompter. O levantamento está em [docs/IDENTIDADE-VISUAL.md](docs/IDENTIDADE-VISUAL.md).

## Plataformas

| Plataforma | Como funciona |
| --- | --- |
| **YouTube** (Data API v3) | Login OAuth 2.0 com `access_token`, `refresh_token` e `expires_at` salvos e renovados automaticamente. Usa **um `liveStream` fixo e reutilizável** (a mesma URL e chave em todas as lives). Para cada live faz `liveBroadcasts.insert` (título, descrição, horário, visibilidade) e `bind`. Na liberação, primeiro reaplica a visibilidade escolhida (`liveBroadcasts.update`, parte `status`) e depois faz `transition → live`; o encerramento é `complete`. |
| **Facebook** (Live Video API) | Login → token de longa duração → **Page Access Token** salvo. Cria o `live_video` na página e separa o `secure_stream_url` em servidor e chave. Liberação: `LIVE_NOW`. Encerramento: `end_live_video`. |
| **Instagram** (opcional) | Não existe API pública para criar a live: a URL e a Stream Key vêm do **Instagram Live Producer**. **Pré-requisito obrigatório:** conta **profissional** (Criador de Conteúdo ou Comercial) **com a função de Live liberada**. O sistema exige essa confirmação na aba Contas, valida a URL `rtmps://` e recusa o destino sem isso. **Quem libera a live do Instagram é o operador**, apertando "Transmitir ao vivo" no próprio Instagram: a Meta não oferece API pública para um programa de fora iniciar a live do Instagram, e a chave muda a cada transmissão (por isso o programa semanal não leva o Instagram; cole a chave nova em **Editar**, no dia). Só parceiros aprovados pela Meta têm acesso a uma integração de Live; isso não está ao nosso alcance. |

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
│   ├── bin/app.rs               app com janela (Windows/macOS/Linux)
│   ├── bin/servidor.rs          CLI: servir | gerar-chaves | simulador | soak
│   ├── desktop/                 janela (egui): tema, configuração local, telas do passo a passo
│   ├── lib.rs  config.rs  db.rs  error.rs  models.rs  repo.rs  state.rs  util.rs
│   ├── agents/                  AuthToken, StreamMetadata, SchedulerGoLive
│   ├── api/                     rotas REST + painel embutido
│   ├── platforms/               google.rs, youtube.rs, facebook.rs, instagram.rs
│   ├── simulador.rs             APIs falsas (testes e soak)
│   └── soak/                    SoakTestAgent, métricas, cliente do MediaMTX
├── web/                         painel (HTML/CSS/JS sem build) + testes Node.js 24
├── tests/                       integração (api.rs) e soak curto (soak_curto.rs)
├── soak/                        mediamtx.yml + scripts (SÓ para o soak)
├── assets/                      ícones e fontes do Sintonia (Space Grotesk, IBM Plex)
├── packaging/                   Windows (LEIA-ME), macOS (.app), Linux (.desktop, instalar.sh)
├── docs/                        API.md, IDENTIDADE-VISUAL.md, images/
└── .github/workflows/           ci.yml, soak.yml
```

## Baixar e abrir (app com janela)

O CI gera os pacotes a cada push (aba **Actions** → execução → **Artifacts**):

| Sistema | Pacote | Como abrir |
| --- | --- | --- |
| Windows (x64) | `sintonia-social-windows-x64.zip` | descompacte e dê dois cliques em **Sintonia Social.exe** (veja o `LEIA-ME.txt`) |
| macOS (Apple Silicon e Intel) | `sintonia-social-macos-universal.zip` | descompacte e arraste **Sintonia Social.app** para Aplicativos. Na primeira vez: botão direito → Abrir |
| Linux (x64 e arm64) | `sintonia-social-linux-<arq>.tar.gz` | descompacte e rode `./instalar.sh` (fica no menu de aplicativos). Precisa de `libxkbcommon-x11-0` e `libgl1` |

No primeiro uso, o app cria sozinho a configuração e as chaves:

| Sistema | Pasta |
| --- | --- |
| Windows | `%APPDATA%\Sintonia\Sintonia-Social\` |
| macOS | `~/Library/Application Support/br.Sintonia.Sintonia-Social/` |
| Linux | `~/.config/sintonia-social/` (configuração) e `~/.local/share/sintonia-social/` (banco e log) |

Depois é só seguir a tela: **Ajustes** (credenciais do Google e da Meta),
**Contas** (conectar), **Nova live** e **Entrar no ar**. Em **Dados para o
encoder** estão o endereço e a chave para o software estilo vMix.

## Rodar a partir do código

É preciso ter o Rust (via [rustup](https://rustup.rs); a versão vem do
`rust-toolchain.toml`). O SQLite e o TLS (rustls) vêm compilados junto. No
Linux, a janela precisa de `libxkbcommon-dev libwayland-dev libgl1-mesa-dev`
para compilar.

```bash
cargo run --release
```

Esse comando abre o app com janela. Para o servidor sem janela, copie o
`.env.example` para `.env`:

```bash
cp .env.example .env
```

```bash
cargo run --release --bin sintonia-social-servidor -- gerar-chaves
```

Cole o `ADMIN_TOKEN` e a `ENCODER_API_KEY` gerados no `.env`, preencha as
credenciais do Google e da Meta e suba o servidor:

```bash
cargo run --release --bin sintonia-social-servidor
```

Abra o painel em `http://127.0.0.1:8787`, entre com o `ADMIN_TOKEN` e conecte
as contas na aba **Contas**. Para compilar só o servidor, sem as bibliotecas
da janela, use `--no-default-features`.

### Testar o painel sem contas reais

```bash
cargo run --bin sintonia-social-servidor -- simulador --porta 8790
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

Programa semanal (seg a sex às 12:00, entra sozinho):

```bash
curl -s -X POST "$B/api/recorrencias" -H "Authorization: Bearer $ADMIN_TOKEN" -H "Content-Type: application/json" \
  -d '{"title":"Jornal do Meio-Dia","dias":[1,2,3,4,5],"hora":"12:00","platforms":["youtube","facebook"]}'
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
cargo run --release --no-default-features --features soak --bin sintonia-social-servidor -- soak --minutos 60 --ffmpeg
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
