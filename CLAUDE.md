# Sintonia — guia para a IA

Sistema de rotina de TV (React + Vite no `client/`, Node/Express + SQLite no
`server/`). Público: redação, comercial (OPEC) e operação de uma emissora no
Brasil — **interface, mensagens, commits e documentação em português do Brasil**.

## Onde mexer

- Mapa do código: `docs/ai/repository-map.md`. Ache arquivo/símbolo com
  `python3 .claude/scripts/atualizar_mapa.py --find <termo>` (atualiza o índice antes).
- Guia por tipo de pedido: `docs/ARQUITETURA.md`. Rotas e dados: `docs/API.md`.
- Regra de veiculação da OPEC (dias da semana **ou** datas específicas da P.I.):
  só em `client/src/lib/opec.js` (`noArNoDia`). OPEC, Espelho, Início e Relatórios usam ela.
- Cor da sigla do programa: `client/src/lib/programas.js` + `SiglaBadge` + `server/programaCor.js`.

## Comandos

- `npm ci --prefix client && npm ci --prefix server`
- `npm run build --prefix client` — build do front (o CI roda o mesmo)
- `node --check server/index.js` — sintaxe do servidor
- `node qa/screenshots/gerar.mjs` — regenera as imagens do README (servidor descartável)
- Servidor de teste: `DB_PATH=/tmp/x.db PORT=3001 node server/index.js` (`admin`/`admin123`). **Nunca** use o banco real.

## Regras que não podem quebrar

1. **Contrato com o Sintonia Teleprompter** (`docs/CONTRATO-TELEPROMPTER.md`):
   login, `GET/PUT /api/espelho`, campos do espelho, `programaCor`, TXT e cores dos selos.
   Ao mexer em qualquer arquivo do contrato (o hook de `.claude/settings.json`
   avisa sozinho; ou rode `python3 .claude/scripts/contrato_teleprompter.py`),
   use o agente `sintonia-guardiao-teleprompter` e **abra automaticamente um PR
   no repositório LuizStSantos/Sintonia-Teleprompter** com o ajuste, na mesma
   entrega. Mudanças só compatíveis: campo novo opcional, nada removido/renomeado.
2. **Dados antigos continuam valendo**: as coleções são JSON no SQLite; campo
   novo é sempre opcional e com padrão que mantém o comportamento antigo.
3. Toda rota nova passa por `requireAuth` e pela permissão da aba; rotas fixas
   ficam **antes** de `/api/:collection`.
4. Cores só por variáveis CSS (tema claro e escuro).
5. Toda entrega anota em `CHANGELOG.md` (`## [Não lançado]`). Mudou a tela →
   regenere as imagens (`qa/screenshots/gerar.mjs`) e confira o README.

## Agentes (`.claude/agents/`)

| Agente | Quando |
| --- | --- |
| `sintonia-orquestrador` | pedido grande, várias partes (não vota) |
| `sintonia-guardiao-teleprompter` | mudança que pode afetar o teleprompter → abre o PR lá |
| `sintonia-revisor-frontend` / `-backend` / `-seguranca` | revisão independente, só leitura |
| `sintonia-qa-telas` | imagens do README e conferência visual |
| `sintonia-documentacao` | docs e CHANGELOG depois da mudança |
| `sintonia-release` | versão, CHANGELOG, tag e GitHub Release (só a pedido) |

Tarefa pequena não precisa de agente. Nunca diga que testou o que não rodou.
