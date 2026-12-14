# Changelog

Todas as mudanças do Sintonia. Versão do produto = versão do cliente
(`client/package.json`); a do servidor vem entre parênteses. Formato baseado
em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).

## [Não lançado]

### Adicionado
- **Sintonia Social** (`sintonia-social/`): projeto novo, em Rust, separado do
  servidor Node e do cliente React. Controla as transmissões ao vivo no
  YouTube, no Facebook e no Instagram e entrega URL e Stream Key ao software
  estilo vMix. Tem CI próprio (`.github/workflows/sintonia-social.yml`), que só
  roda quando a pasta muda. Detalhes em `sintonia-social/README.md`.
  Tem também um app com janela para Windows, macOS e Linux, com a marca padrão
  do Sintonia e telas em passo a passo. Inclui programa semanal (dias + hora,
  reaproveitando a live e trocando só título e descrição) e visibilidade do
  YouTube reaplicada na hora de entrar no ar. O Instagram abre numa janela
  própria com login salvo, aceita colar a URL e a chave juntas e tem aviso no
  topo (o clique de "Transmitir ao vivo" continua sendo do operador).

## [1.48.0] — 2026-12-07

Cliente 1.48.0 · servidor 1.27.0

### Adicionado
- Imagem Docker pronta no GitHub Packages (`ghcr.io/luizstsantos/sintonia`):
  publicada a cada versão (`latest`, `X.Y.Z`, `X.Y`) e a cada mudança na
  `main` (tag `main`). Atualizar o servidor agora é `docker compose pull &&
  docker compose up -d`; `docker compose up -d --build` continua funcionando.

### Removido
- OPEC: filtro "Todos os dias" (dia da semana) da barra de busca. Para ver o
  que vai ao ar num dia, use **Ver para o dia**, que também considera as
  datas específicas da P.I.

## [1.47.0] — 2026-12-07

Cliente 1.47.0 · servidor 1.27.0

### Adicionado
- **OPEC — datas específicas**: cada inserção pode ir ao ar em dias da
  semana (como antes) **ou** em datas exatas escolhidas num calendário. Resolve
  o material que vai numa sexta e não na outra.
- **OPEC — Nova inserção por P.I. ou avulsa**: ao clicar em "Nova inserção",
  escolha **Por P.I.** — copia a grade do pedido de inserção (peças A, B, C… ×
  programas × dias do mês, com totais por dia/programa como no papel) e cria uma
  inserção por peça × programa com as datas exatas, etiquetada com o nº da P.I. —
  ou **Avulsa** (um VT só).
- **Programas — cor da sigla**: automática, uma das cores prontas ou qualquer
  outra; usada no selo do Espelho, da OPEC e dos Programas.
- **Espelho — cabeçalho do programa no editor**: ao abrir/editar um espelho,
  aparece uma faixa com a cor do programa, a sigla em destaque (cor sólida, texto
  branco ou escuro conforme a cor), o nome do programa e a data e o horário. A
  lista de escolha do programa também mostra o selo colorido da sigla.
- **Espelho impresso**: a sigla na cor do programa (e o nome do programa) no
  topo da folha, ao lado de "Sintonia". Sai colorida mesmo sem marcar "gráficos
  de fundo" na impressão.
- `qa/screenshots/gerar.mjs` aceita `--tema claro` e `--saida <pasta>`, e gera
  também a folha impressa do espelho (`docs/images/espelho-impressao.png`).
- **API**: `GET /api/espelho` devolve `programaCor` (cor atual do programa) para
  o Sintonia Teleprompter desenhar o selo com a mesma cor (no teleprompter:
  LuizStSantos/Sintonia-Teleprompter#5).
- **Imagens do sistema no README**, geradas por `qa/screenshots/gerar.mjs` com
  servidor descartável e dados fictícios.
- **Organização do projeto**: `CLAUDE.md`, agentes em `.claude/agents/`
  (orquestrador, guardião do Teleprompter, revisores, QA de telas,
  documentação, release), mapa do repositório (`docs/ai/`), contrato com o
  Teleprompter (`docs/CONTRATO-TELEPROMPTER.md`) com detector automático e
  hook, CI (`Validar`) e release automática pela tag da versão.

### Corrigido
- **Tempo de break do Espelho** contava comerciais da OPEC que não iam ao ar
  naquele dia. Agora OPEC, Espelho, Início e Relatórios usam uma regra só
  (`noArNoDia`), que entende as datas específicas.

### Mudado
- Espelho: "Baixar PDF" virou **Imprimir** e "Baixar TXT (teleprompter)" virou **Baixar TXT**.
- Aba do navegador: só **Sintonia** (sem "— TV").
- OPEC e Relatórios: coluna "Dias da semana" virou **Quando vai ao ar**.

## [1.46.0] — 2026-11-30

Cliente 1.46.0 · servidor 1.26.0 — versão inicial publicada no GitHub.
