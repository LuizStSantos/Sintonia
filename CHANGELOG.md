# Changelog

Todas as mudanças do Sintonia. Versão do produto = versão do cliente
(`client/package.json`); a do servidor vem entre parênteses. Formato baseado
em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).

## [Não lançado]

## [1.52.1] — 2026-12-28

Cliente 1.52.1 · servidor 1.28.0

### Alterado
- Relatórios: o **contratante** passa a ser o próprio cliente escolhido no
  filtro (sem campo separado). Os dados vêm de Clientes / Fornecedores — o nome
  é comparado sem acento, maiúscula ou pontuação — e, sem cadastro, sai só o
  nome. Uma caixa de marcar tira o contratante do PDF.

## [1.52.0] — 2026-12-28

Cliente 1.52.0 · servidor 1.28.0

### Adicionado
- **Relatórios com os dados das empresas** (Contas a receber, Contas a pagar e
  OPEC): dois campos novos escolhem o que sai no topo do PDF —
  **Prestador do serviço** (empresas cadastradas em Configurações → Geral →
  Empresas nos relatórios: nome fantasia, razão social, CNPJ, endereço,
  telefone, e-mail) e **Contratante** (do cadastro de Clientes / Fornecedores,
  preenchido sozinho pelo cliente escolhido). Cada um pode ficar em "Nenhum".
  Dá para cadastrar várias empresas e trocar a cada relatório.
- API `GET/PUT /api/config/empresas`; o backup passa a levar as empresas
  (campo opcional — backups antigos continuam valendo).

## [1.51.1] — 2026-12-21

Cliente 1.51.1 · servidor 1.27.0

### Corrigido
- Espelho → **Escolher matérias**: "Já veiculadas" passa a considerar só o
  programa do espelho. Matéria que foi ao ar (ou está marcada) apenas em outro
  programa fica em "Ainda não veiculadas". O título de cada grupo mostra a
  sigla (ex.: "Já veiculadas no SC").

## [1.51.0] — 2026-12-21

Cliente 1.51.0 · servidor 1.27.0

### Alterado
- Matérias: a lista abre por status (**Redação → Edição → Pronto**) e, em cada
  status, da mais recente para a mais antiga.

### Corrigido
- Espelho → **Escolher matérias**: matéria já vinculada a um espelho com data
  futura (em qualquer programa) aparecia em "Ainda não veiculadas"; agora vai
  para "Já veiculadas".

## [1.50.0] — 2026-12-21

Cliente 1.50.0 · servidor 1.27.0

### Alterado
- Matérias: a lista abre da mais recente para a mais antiga (pela data de
  entrada; no mesmo dia, a cadastrada por último primeiro). Clicar no
  cabeçalho continua reordenando.
- Espelho → **Escolher matérias**: o pop-up mostra primeiro as que **ainda não
  foram veiculadas** e depois as **já veiculadas**, cada grupo da mais recente
  para a mais antiga, com o título de cada grupo.

## [1.49.0] — 2026-12-14

Cliente 1.49.0 · servidor 1.27.0

### Adicionado
- Matérias: tipo **NV** no formulário.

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
