# Sintonia — sistema de rotina para TV (rundown/gestão diária)

Projeto completo: front-end em React + back-end em Node/Express + banco de
dados SQLite (arquivo local, sem precisar instalar MySQL/Postgres) +
**sistema de login com usuários e permissões por aba** + **sincronização em
tempo real via WebSocket** (se um usuário cria, edita ou apaga algo, todos os
outros conectados veem a mudança na hora, sem precisar recarregar a página) +
**atualização automática após deploy** (quando você sobe uma versão nova com
`docker compose up -d --build`, todo mundo que estiver com o site aberto
recebe um aviso e a página recarrega sozinha, pegando o código novo — sem
precisar avisar ninguém, e sem perder o login).

```
Sintonia/
  server/     -> API (Express) + WebSocket (tempo real) + banco (SQLite) + autenticação
  client/     -> Front-end (React + Vite)
  docs/       -> documentação completa (ver abaixo); docs/images = telas do README
  qa/         -> gerador das imagens do README (servidor descartável + Playwright)
  .claude/    -> agentes, hook e scripts da IA (ver CLAUDE.md)
```

![OPEC: inserções por dias da semana ou datas específicas da P.I.](docs/images/opec.png)

## Telas

| | |
|---|---|
| **Nova inserção por P.I.** — ao criar, escolha "Por P.I." ou "Avulsa"; na P.I. copie a grade do pedido de inserção: peças A, B, C nos dias exatos de cada programa, com os totais do papel.<br/><a href="docs/images/opec-lancar-pi.png"><img src="docs/images/opec-lancar-pi.png" alt="Lançar P.I." /></a> | **Datas específicas** — o VT vai só nos dias marcados no calendário (ou toda semana, como antes).<br/><a href="docs/images/opec-datas.png"><img src="docs/images/opec-datas.png" alt="Datas específicas na OPEC" /></a> |
| **Espelho** — o roteiro do dia, com o tempo de break calculado pela OPEC daquele dia, Imprimir e Baixar TXT.<br/><a href="docs/images/espelho-editor.png"><img src="docs/images/espelho-editor.png" alt="Editor de espelho" /></a> | **Lista de espelhos** — cada programa com o selo colorido da sigla.<br/><a href="docs/images/espelho.png"><img src="docs/images/espelho.png" alt="Lista de espelhos" /></a> |
| **Programas** — a cor da sigla, a mesma no Espelho, na OPEC e no Sintonia Teleprompter.<br/><a href="docs/images/programas-cor.png"><img src="docs/images/programas-cor.png" alt="Cor do programa" /></a> | **Início** — o painel do dia: no ar hoje, vencendo, tarefas e matérias.<br/><a href="docs/images/inicio.png"><img src="docs/images/inicio.png" alt="Início" /></a> |
| **Matérias** — por status (Redação → Edição → Pronto) e, em cada um, da mais recente para a mais antiga.<br/><a href="docs/images/materias.png"><img src="docs/images/materias.png" alt="Matérias" /></a> | **Escolher matérias no Espelho** — primeiro as que ainda não foram ao ar, depois as já veiculadas, cada grupo da mais recente para a mais antiga.<br/><a href="docs/images/espelho-materias.png"><img src="docs/images/espelho-materias.png" alt="Escolher matérias no Espelho" /></a> |
| **Relatório com as empresas** — escolha quem presta o serviço e quem contratou (razão social, CNPJ...) para sair no topo do PDF, ou nenhum.<br/><a href="docs/images/relatorio-opec.png"><img src="docs/images/relatorio-opec.png" alt="Relatório de OPEC com prestador e contratante" /></a> | **Empresas nos relatórios** — cadastre uma ou várias em Configurações → Geral.<br/><a href="docs/images/config-empresas.png"><img src="docs/images/config-empresas.png" alt="Cadastro das empresas dos relatórios" /></a> |

As imagens são do sistema de verdade, com dados fictícios. Para gerar de novo:
`node qa/screenshots/gerar.mjs` (veja `CLAUDE.md`).

## Documentação completa

Este README é só a porta de entrada. Para o resto, veja a pasta `docs/`:

- **[docs/FUNCIONALIDADES.md](./docs/FUNCIONALIDADES.md)** — o que cada aba
  faz (Matérias, OPEC, Espelho, Entrevistados, Financeiro, Relatórios,
  Usuários, Backup...), do ponto de vista de quem usa no dia a dia.
- **[docs/ARQUITETURA.md](./docs/ARQUITETURA.md)** — como o código do
  front-end está organizado (pastas `lib/`, `api/`, `components/`,
  `features/`...), com um guia de "onde eu mexo para..." por tipo de pedido.
- **[docs/API.md](./docs/API.md)** — rotas da API, autenticação, modelo de
  dados no banco e eventos do WebSocket.
- **[docs/CONTRATO-TELEPROMPTER.md](./docs/CONTRATO-TELEPROMPTER.md)** — o
  que o [Sintonia Teleprompter](https://github.com/LuizStSantos/Sintonia-Teleprompter)
  usa deste servidor e a regra para mudar sem quebrar.
- **[CHANGELOG.md](./CHANGELOG.md)** — o que mudou em cada versão.
- **[CLAUDE.md](./CLAUDE.md)** — guia para a IA: mapa do código, agentes e regras.
- **[docs/DEPLOY.md](./docs/DEPLOY.md)** — instalar do zero num servidor,
  atualizar depois de uma mudança de código, backup/restauração pela linha
  de comando, e o que sobrevive (ou não) a uma atualização.

## Rodando com Docker (recomendado)

Um único comando sobe tudo (front, back e banco):

```
docker compose up -d --build
```

Acesse `http://SEU_SERVIDOR:3001`.

A imagem pronta é publicada no GitHub Packages a cada versão
(`ghcr.io/luizstsantos/sintonia:latest`). Para atualizar sem baixar o código:

```
docker compose pull && docker compose up -d
```

O banco SQLite fica num **volume Docker nomeado** (`controle-tv-data`), então
os dados sobrevivem a reinícios e atualizações do container. Guia completo de
instalação do zero, atualização e backup em [docs/DEPLOY.md](./docs/DEPLOY.md).

## Login — primeiro acesso

Na primeira vez que o servidor roda, ele cria automaticamente um usuário
administrador:

```
Usuário: admin
Senha:   admin123
```

**Troque essa senha assim que possível** (aba "Usuários" → editar o admin →
preencher "Nova senha"). Essa aba só aparece para usuários administradores.

### Como funcionam os usuários e permissões
- **Administrador**: vê e edita tudo, inclusive a aba "Usuários" (só admins a veem).
- **Usuário comum**: o admin escolhe, aba por aba, se a pessoa tem:
  - **Sem acesso** — a aba nem aparece no menu dela;
  - **Visualizar** — vê os dados mas não tem botão de criar/editar/excluir;
  - **Editar** — acesso completo naquela aba.
- Mudanças de permissão feitas pelo admin valem **na hora**, sem a pessoa
  precisar deslogar e logar de novo.
- Não é possível excluir ou rebaixar o único administrador restante (evita
  ficar todo mundo trancado pra fora do sistema).
- A sessão dura 12 horas (depois disso, pede login de novo).

### Importante sobre segurança
- Isso só existe nesta versão com servidor (Docker/Node). As outras versões
  do projeto (artifact do chat, `.zip` local com localStorage) **não têm
  login de verdade** — não dá pra proteger dados só no navegador, qualquer
  pessoa com acesso ao computador veria tudo pelo DevTools.
- Se for expor esse servidor na internet (não só na rede local), use HTTPS
  na frente (ex: Nginx, Caddy, Cloudflare Tunnel) e defina a variável de
  ambiente `COOKIE_SECURE=true` — sem HTTPS, o cookie de sessão trafega sem
  criptografia. Detalhes em [docs/DEPLOY.md](./docs/DEPLOY.md).
- O segredo usado para assinar as sessões (JWT) é gerado automaticamente e
  salvo num arquivo `.jwt-secret` ao lado do banco de dados. Se quiser fixar
  você mesmo, defina a variável de ambiente `JWT_SECRET`.

## Rodando sem Docker / desenvolvimento local

Ver [docs/DEPLOY.md](./docs/DEPLOY.md) — cobre instalação sem Docker, modo de
desenvolvimento (`npm run dev`) e onde ficam os dados nesse caso
(`server/data.db`).
