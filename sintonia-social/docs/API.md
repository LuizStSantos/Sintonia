# API do Sintonia Social

Todas as respostas são JSON. Os erros vêm no formato
`{"erro": "<codigo>", "mensagem": "<texto em português>"}`.

| Código | HTTP | Quando |
| --- | --- | --- |
| `validacao` | 422 | dado inválido (título, Instagram sem pré-requisito...) |
| `nao_autorizado` | 401 | token ou chave ausente ou errado |
| `nao_encontrado` | 404 | live inexistente |
| `conflito` | 409 | liberar uma live que já está no ar, encerrar duas vezes |
| `nao_conectado` / `nao_configurado` | 412 | plataforma sem login ou sem credenciais no `.env` |
| `falha_plataforma` | 502 | YouTube ou Meta recusou ou não respondeu |
| `interno` | 500 | erro inesperado (o detalhe fica no log) |

## Autenticação

| Rotas | Como autenticar |
| --- | --- |
| `GET /health`, painel (`/`), `/oauth/*/callback` | pública (os callbacks exigem um `state` de uso único) |
| `/api/*` | `Authorization: Bearer $ADMIN_TOKEN` |
| `/api/encoder/*` | `X-API-Key: $ENCODER_API_KEY` |

Uma chave não abre a área da outra.

## Rotas

| Método | Rota | Agente | Descrição |
| --- | --- | --- | --- |
| GET | `/health` | — | saúde (banco, versão, uptime) |
| POST | `/api/lives` | Metadados | cria a live e prepara os destinos |
| GET | `/api/lives?status=&limit=` | — | lista as lives (chaves mascaradas) |
| GET | `/api/lives/{id}` | — | detalhe |
| PATCH | `/api/lives/{id}` | Metadados | muda título, descrição, horário ou Instagram e propaga às plataformas |
| POST | `/api/lives/{id}/prepare` | Metadados | refaz os destinos que falharam |
| POST | `/api/lives/{id}/go-live` | Agendamento | libera agora |
| POST | `/api/lives/{id}/end` | Agendamento | encerra em todas as plataformas |
| GET | `/api/lives/{id}/events` | — | histórico da live |
| GET | `/api/encoder/active-targets` | — | **para o encoder**: URL + Stream Key completas |
| GET | `/api/auth/status` | Auth | situação dos logins |
| POST | `/api/auth/{youtube\|facebook}/url` | Auth | URL de login (OAuth) |
| POST | `/api/auth/youtube/refresh` | Auth | renova o token agora |
| POST | `/api/auth/facebook/token` | Auth | `{"user_access_token": "..."}`: conecta sem passar pelo navegador |
| DELETE | `/api/auth/{youtube\|facebook}` | Auth | esquece o login |
| GET/PUT | `/api/instagram/conta` | — | pré-requisito do Instagram |
| GET/POST | `/api/youtube/stream` | Metadados | vê ou cria/confere o stream fixo |
| GET | `/api/soak/status` | Soak | soak em andamento e último resultado |

### `POST /api/lives`

```json
{
  "title": "Jornal do Meio-Dia",
  "description": "Edição de hoje",
  "scheduled_at": "2026-12-14T15:00:00Z",
  "auto_publish": true,
  "privacy": "public",
  "platforms": ["youtube", "facebook"],
  "instagram": { "rtmp_url": "rtmps://edgetee-upload-...:443/rtmp/", "stream_key": "1791...?s_bl=1" }
}
```

- `title`: obrigatório, até 100 caracteres, sem `<` nem `>` (regra do YouTube).
- `description`: até 5000 caracteres.
- `auto_publish` exige `scheduled_at`.
- `platforms` vale por padrão `["youtube","facebook"]`.
- `instagram` é opcional e exige a conta confirmada em `PUT /api/instagram/conta`
  com `account_type` igual a `creator` ou `business` e `live_enabled: true`. A
  URL precisa começar com `rtmps://`.

### Estados

Live: `scheduled` → `ready` → `starting` → `live` → `ended`. Qualquer etapa pode ir para `error`.

Destino: `pending`, `ready`, `waiting_signal` (o YouTube ainda não recebe o
sinal; o agente tenta de novo por `GOLIVE_RETRY_MINUTES`), `live`, `manual`
(Instagram: o operador libera no Live Producer), `ended`, `error`.

### `GET /api/encoder/active-targets`

Lista as lives `live` e `starting`, e também as `ready`/`scheduled` sem horário
ou com horário até `ENCODER_LOOKAHEAD_MINUTES` à frente. Só entram os destinos
que têm URL e chave. A resposta vem com `Cache-Control: no-store`.

```json
{
  "generated_at": "2026-12-14T15:00:00Z",
  "lives": [{
    "live_id": "a5bc68f8-...", "title": "Jornal do Meio-Dia", "description": "Edição de hoje",
    "status": "live", "scheduled_at": null,
    "targets": [
      { "platform": "youtube", "rtmp_url": "rtmps://a.rtmps.youtube.com/live2", "stream_key": "xxxx-xxxx", "status": "live" },
      { "platform": "facebook", "rtmp_url": "rtmps://live-api-s.facebook.com:443/rtmp/", "stream_key": "FB-...", "status": "live" },
      { "platform": "instagram", "rtmp_url": "rtmps://edgetee-upload-...:443/rtmp/", "stream_key": "1791...", "status": "manual" }
    ]
  }]
}
```

Para o software estilo vMix, a URL completa de cada destino é `rtmp_url` + `stream_key`.
