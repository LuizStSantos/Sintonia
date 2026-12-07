# Contrato com o Sintonia Teleprompter

O [Sintonia Teleprompter](https://github.com/LuizStSantos/Sintonia-Teleprompter)
(Rust + egui, repositório separado) conversa com este servidor. Tudo o que está
nesta página é **contrato**: mudar sem ajustar o teleprompter quebra a equipe no
ar. Quem mexe aqui abre, na mesma entrega, um PR no teleprompter (veja
"Regra automática" no fim).

## Rotas da API usadas

| Rota | Para quê | Código no teleprompter |
| --- | --- | --- |
| `POST /api/auth/login` `{username, password}` | login; devolve o usuário e o cookie de sessão | `crates/sintonia-api/src/lib.rs` |
| `GET /api/auth/me` | testa se o endereço é um Sintonia (401 sem sessão) | idem |
| `POST /api/auth/logout` | sair | idem |
| `GET /api/espelho` | lista de espelhos (com os itens) | idem |
| `PUT /api/espelho/:id` | grava o texto editado no prompter (o registro inteiro, buscado de novo antes) | idem, `salvar_textos` |

O cookie de sessão é o `COOKIE_NAME` de `server/auth.js`.

## Campos do espelho lidos

`id`, `titulo`, `data` (AAAA-MM-DD), `programaNome`, `programaSigla`,
`programaCor`, `horarioPrograma` e `itens[]` com `id`, `tipo`
(`materia`, `entrevistado`, `custom`, `passagem`...), `retranca`, `duracao`,
`texto`. O título automático começa com `ESPELHO DO PROGRAMA:` (o
teleprompter tira esse prefixo).

### Cor da sigla (`programaCor`) — desde o Sintonia 1.47.0

- `GET /api/espelho` devolve em cada espelho `programaCor`: `"#RRGGBB"` (a cor
  **atual** do programa na aba Programas) ou `""` (cor automática).
  Ver `server/programaCor.js`.
- Com `""`, a cor sai da sigla: `h = h * 31 + código UTF-16` (32 bits) e
  `h % 5` escolhe azul, verde, âmbar, roxo, turquesa (`tomDoPrograma` em
  `client/src/lib/espelho.js`; `Tom::do_programa` no teleprompter).
- Com uma cor, o selo é desenhado como o `.badge-cor` do CSS: fundo = 16% da
  cor sobre o painel, borda = 40% da cor sobre o painel, texto = 85% da cor
  misturada ao texto do tema.
- O teleprompter pode mandar `programaCor` de volta no `PUT`; o servidor aceita
  e, na leitura, sempre troca pela cor atual do programa.

## Formato do TXT ("Baixar TXT" no Espelho)

Compatível com o Apotec: `//` separa laudas e `<<` `>>` marcam destaque. O
teleprompter também abre esse arquivo (`Roteiro::do_txt`).

## Regra automática

1. `python3 .claude/scripts/contrato_teleprompter.py` diz se as mudanças da
   branch tocam algum arquivo do contrato (também roda sozinho como hook do
   Claude Code a cada edição — `.claude/settings.json`).
2. Se tocar, o agente `sintonia-guardiao-teleprompter` avalia o impacto e
   **abre um PR no Sintonia Teleprompter** com o ajuste, ligando os dois PRs.
3. Mudanças só para frente: campo novo é opcional e o teleprompter antigo
   continua funcionando (ignora o que não conhece). Nunca remova nem renomeie
   campo sem antes o teleprompter estar publicado com a troca.
