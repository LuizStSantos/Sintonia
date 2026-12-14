# Diagnóstico visual do ecossistema Sintonia

Levantamento feito lendo os três repositórios em 14/12/2026:

| Repositório | Tecnologia da interface | Onde está o tema |
| --- | --- | --- |
| **Sintonia** | React + Vite (web) | `client/src/styles/index.css`, `client/src/lib/theme.js`, `client/src/components/common/BrandIcon.jsx` |
| **Sintonia Stream** | Rust + egui | `crates/sintonia-ui/src/theme.rs`, `assets/icons/favicon.svg` |
| **Sintonia Teleprompter** | Rust + egui | `crates/teleprompter/src/visual/tema.rs`, `crates/teleprompter/assets/favicon.svg` |

Consegui ler os três. Os dois apps em Rust dizem no código que copiam as cores
do site do Sintonia, então a fonte da verdade é o `index.css` do Sintonia, e o
Sintonia Social usa os mesmos valores.

## Cores (tokens)

| Token | Escuro (padrão) | Claro (`data-theme="claro"`) | Uso |
| --- | --- | --- | --- |
| `--bg` | `#14161A` | `#F4F5F7` | fundo geral |
| `--panel` | `#1B1E24` | `#FFFFFF` | sidebar, cartões, tabela |
| `--panel-2` | `#21252C` | `#ECEEF1` | item ativo e hover |
| `--border` | `#2A2E37` | `#C7CBD1` | bordas (no tema claro os campos ganham 1,5px) |
| `--text` | `#F0F1F3` | `#15171B` | texto |
| `--text-dim` | `#9096A1` | `#464B54` | rótulos |
| `--text-dimmer` | `#5D636F` | `#6B7078` | legendas |
| `--red` | `#E4372B` | `#C22A1F` | marca, botão principal, **no ar** |
| `--amber` | `#E8A93A` | `#96650E` | atenção / transição |
| `--green` | `#4CAF6D` | `#1E7A45` | pronto / preview |
| `--blue` | `#4C8BE8` | `#1D5FC2` | informação / agendado |

A convenção de tally do Sintonia Stream é **vermelho = no ar (Program),
verde = pronto (Preview), âmbar = transição/atenção**. O Sintonia Social usa a
mesma.

## Tipografia

- **Space Grotesk** (500/600): títulos e marca (`.brand-title`, `.topbar h1`)
- **IBM Plex Sans** (400/500): texto
- **IBM Plex Mono**: relógio, horários, chaves e URLs

## Marca e ícones

- O ícone é um quadrado vermelho `#E4372B` com cantos de 14/64 e uma antena
  branca de traço 2. É o mesmo arquivo nos três projetos e está copiado em
  `web/favicon.svg`.
- Na sidebar: ícone de 36px + título "Sintonia Social" + subtítulo em `--text-dimmer`.
- Os ícones de navegação seguem o estilo lucide (traço 2, pontas redondas,
  `currentColor`), como no Sintonia.

## Componentes reaproveitados

| Sintonia | Sintonia Social |
| --- | --- |
| `.sidebar` de 236px, `.brand`, `.nav-item` (ativo com borda esquerda vermelha) | igual |
| `.topbar h1` (22px, Space Grotesk) | igual |
| `.btn-primary` (vermelho) / `.btn-ghost` / `.danger` | igual |
| `.badge` + `-green/-amber/-red/-blue/-purple/-gray`, com variante do tema claro | igual; as cores viraram variáveis (`--badge-*`) |
| Tema claro em `localStorage["sintonia:theme"] = "claro"` | mesma chave e mesmo valor |
| Relógio na base da sidebar | igual (IBM Plex Mono) |

## Badges de status do Sintonia Social

| Estado | Badge |
| --- | --- |
| Agendada | `badge-blue` |
| Pronta / destino pronto | `badge-green` |
| Liberando / aguardando sinal | `badge-amber` |
| **No ar** | `badge-live`: vermelho cheio com ponto pulsando, como o tally de Program |
| Instagram (liberar no app) | `badge-purple` |
| Encerrada | `badge-gray` |
| Erro | `badge-red` |

## Diferença de propósito

No Sintonia, os `.badge-*` usam hexadecimais direto no CSS. No Sintonia Social,
seguindo a regra do ecossistema de **usar cor só por variável CSS**, os mesmos
valores ficam nos blocos `:root` e `:root[data-theme="claro"]`.
`web/scripts/verificar-css.mjs`, que o CI roda, garante que não aparece cor
fora deles e que o tema claro define todas as variáveis.

Imagens: `docs/images/painel-lives-escuro.png`, `painel-lives-claro.png`,
`painel-contas-escuro.png`, `painel-contas-claro.png`.
