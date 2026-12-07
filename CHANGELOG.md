# Changelog

Todas as mudanças do Sintonia. Versão do produto = versão do cliente
(`client/package.json`); a do servidor vem entre parênteses. Formato baseado
em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).

## [Não lançado]

### Adicionado
- **Espelho — cabeçalho do programa no editor**: ao abrir/editar um espelho,
  aparece uma faixa com a cor do programa, a sigla em destaque (cor sólida, texto
  branco ou escuro conforme a cor), o nome do programa e a data e o horário. A
  lista de escolha do programa também mostra o selo colorido da sigla.
- **Espelho impresso**: a sigla na cor do programa (e o nome do programa) no
  topo da folha, ao lado de "Sintonia". Sai colorida mesmo sem marcar "gráficos
  de fundo" na impressão.
- **OPEC — Nova inserção pergunta o tipo**: ao clicar em "Nova inserção",
  escolha **Por P.I.** (grade do pedido de inserção) ou **Avulsa** (um VT só).
  O botão separado "Lançar P.I." da barra saiu.
- `qa/screenshots/gerar.mjs` aceita `--tema claro` e `--saida <pasta>`, e gera
  também a folha impressa do espelho (`docs/images/espelho-impressao.png`).

## [1.47.0] — 2026-12-07

Cliente 1.47.0 · servidor 1.27.0

### Adicionado
- **OPEC — datas específicas**: cada inserção pode ir ao ar em dias da
  semana (como antes) **ou** em datas exatas escolhidas num calendário. Resolve
  o material que vai numa sexta e não na outra.
- **OPEC — Lançar P.I.**: copia a grade do pedido de inserção (peças A, B, C…
  × programas × dias do mês, com totais por dia/programa como no papel) e cria
  uma inserção por peça × programa com as datas exatas, etiquetada com o nº da P.I.
- **Programas — cor da sigla**: automática, uma das cores prontas ou qualquer
  outra; usada no selo do Espelho, da OPEC e dos Programas.
- **API**: `GET /api/espelho` devolve `programaCor` (cor atual do programa) para
  o Sintonia Teleprompter desenhar o selo com a mesma cor.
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
