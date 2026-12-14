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
  ao Stream) e frases simples ("Entrar no ar", "Encerrar"). A tela escolhida é
  o **passo a passo** (1 Conectar contas, 2 Criar a live, 3 Entrar no ar).
- **Programa semanal** (`/api/recorrencias` e "Toda semana" no app): dias da
  semana + hora. O agente de agendamento cria cada live um dia antes
  (`RECORRENCIA_ANTECEDENCIA_HORAS`), sem duplicar, e ela entra sozinha no
  horário. É só trocar o título e a descrição do dia em **Editar**. O programa
  pode ser editado, pausado e apagado. Lives novas trazem `recorrencia_id`
  (opcional).
- No app: **Editar** uma live (título, descrição, visibilidade e a chave do
  Instagram do dia) e **Usar de novo** uma live encerrada.
- **Visibilidade no YouTube** (Pública, Não listada, Privada) ao criar e ao
  editar. Na hora de entrar no ar, o app reaplica essa visibilidade antes do
  `transition → live`. Assim a live não fica privada mesmo que o YouTube Studio
  a tenha deixado assim ("deixar privado ao terminar").
- Aviso "Falta 1 clique no Instagram", com explicação: a Meta não deixa
  programa de fora iniciar a live do Instagram.
- Instagram mais rápido no app, sem automação:
  - "Abrir o Instagram" abre o Chrome/Edge numa janela própria do Sintonia
    Social, com perfil separado e login salvo (`NAVEGADOR_INSTAGRAM` escolhe
    outro navegador);
  - colar a URL e a chave juntas separa as duas sozinho;
  - faixa no topo 15 min antes e quando a live entra no ar, com a janela
    piscando na barra de tarefas, e o botão "Já apertei".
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
