//! YouTube Data API v3: liveStreams (stream fixo), liveBroadcasts (insert,
//! update, bind, transition).

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{PlatformError, enviar};

#[derive(Debug, Clone)]
pub struct YouTubeClient {
    pub http: reqwest::Client,
    pub base: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamYoutube {
    pub id: String,
    pub ingestion_address: String,
    pub rtmps_ingestion_address: Option<String>,
    pub stream_name: String,
}

#[derive(Debug, Clone)]
pub struct DadosTransmissao<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub scheduled_at: DateTime<Utc>,
    pub privacy: &'a str,
}

#[derive(Deserialize)]
struct Lista {
    #[serde(default)]
    items: Vec<Value>,
}

fn stream_de(v: &Value) -> Result<StreamYoutube, PlatformError> {
    let info = &v["cdn"]["ingestionInfo"];
    let s = |x: &Value| x.as_str().map(str::to_string);
    Ok(StreamYoutube {
        id: s(&v["id"]).ok_or_else(|| PlatformError::Resposta("liveStream sem id".into()))?,
        ingestion_address: s(&info["ingestionAddress"])
            .ok_or_else(|| PlatformError::Resposta("liveStream sem ingestionAddress".into()))?,
        rtmps_ingestion_address: s(&info["rtmpsIngestionAddress"]),
        stream_name: s(&info["streamName"])
            .ok_or_else(|| PlatformError::Resposta("liveStream sem streamName".into()))?,
    })
}

/// Erros do YouTube que significam "o encoder ainda não está mandando sinal".
fn sem_sinal(e: PlatformError) -> PlatformError {
    match e {
        PlatformError::Api {
            motivo, mensagem, ..
        } if motivo == "errorStreamInactive" || motivo == "invalidTransition" => {
            PlatformError::SemSinal(format!("{motivo}: {mensagem}"))
        }
        outro => outro,
    }
}

fn rfc3339(d: DateTime<Utc>) -> String {
    d.to_rfc3339_opts(SecondsFormat::Secs, true)
}

impl YouTubeClient {
    fn url(&self, caminho: &str) -> String {
        format!("{}/{caminho}", self.base.trim_end_matches('/'))
    }

    /// Cria o liveStream reutilizável (resolução/frame rate variáveis).
    pub async fn criar_stream(
        &self,
        token: &str,
        titulo: &str,
    ) -> Result<StreamYoutube, PlatformError> {
        let corpo = json!({
            "snippet": { "title": titulo },
            "cdn": { "ingestionType": "rtmp", "resolution": "variable", "frameRate": "variable" },
            "contentDetails": { "isReusable": true },
        });
        let v: Value = enviar(
            self.http
                .post(self.url("liveStreams"))
                .bearer_auth(token)
                .query(&[("part", "snippet,cdn,contentDetails,status")])
                .json(&corpo),
            1,
        )
        .await?;
        stream_de(&v)
    }

    pub async fn buscar_stream(
        &self,
        token: &str,
        id: &str,
    ) -> Result<Option<StreamYoutube>, PlatformError> {
        let l: Lista = enviar(
            self.http
                .get(self.url("liveStreams"))
                .bearer_auth(token)
                .query(&[("part", "id,cdn"), ("id", id)]),
            3,
        )
        .await?;
        l.items.first().map(stream_de).transpose()
    }

    /// Cria o liveBroadcast. `enableMonitorStream=false` permite ir direto de
    /// `ready` para `live` sem passar por `testing`.
    pub async fn criar_transmissao(
        &self,
        token: &str,
        d: &DadosTransmissao<'_>,
    ) -> Result<String, PlatformError> {
        let corpo = json!({
            "snippet": {
                "title": d.title,
                "description": d.description,
                "scheduledStartTime": rfc3339(d.scheduled_at),
            },
            "status": { "privacyStatus": d.privacy, "selfDeclaredMadeForKids": false },
            "contentDetails": {
                "enableAutoStart": false,
                "enableAutoStop": true,
                "monitorStream": { "enableMonitorStream": false },
            },
        });
        let v: Value = enviar(
            self.http
                .post(self.url("liveBroadcasts"))
                .bearer_auth(token)
                .query(&[("part", "snippet,status,contentDetails")])
                .json(&corpo),
            1,
        )
        .await?;
        v["id"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| PlatformError::Resposta("liveBroadcast sem id".into()))
    }

    pub async fn atualizar_transmissao(
        &self,
        token: &str,
        id: &str,
        d: &DadosTransmissao<'_>,
    ) -> Result<(), PlatformError> {
        let corpo = json!({
            "id": id,
            "snippet": {
                "title": d.title,
                "description": d.description,
                "scheduledStartTime": rfc3339(d.scheduled_at),
            },
            "status": { "privacyStatus": d.privacy, "selfDeclaredMadeForKids": false },
        });
        let _: Value = enviar(
            self.http
                .put(self.url("liveBroadcasts"))
                .bearer_auth(token)
                .query(&[("part", "snippet,status")])
                .json(&corpo),
            3,
        )
        .await?;
        Ok(())
    }

    /// Só a visibilidade (`public`, `unlisted`, `private`). Usado na hora de
    /// entrar no ar: o YouTube Studio pode ter deixado a transmissão privada
    /// (ex.: "deixar privado ao terminar" numa live reaproveitada).
    pub async fn definir_privacidade(
        &self,
        token: &str,
        id: &str,
        privacy: &str,
    ) -> Result<(), PlatformError> {
        let corpo = json!({
            "id": id,
            "status": { "privacyStatus": privacy, "selfDeclaredMadeForKids": false },
        });
        let _: Value = enviar(
            self.http
                .put(self.url("liveBroadcasts"))
                .bearer_auth(token)
                .query(&[("part", "status")])
                .json(&corpo),
            3,
        )
        .await?;
        Ok(())
    }

    pub async fn vincular(
        &self,
        token: &str,
        broadcast_id: &str,
        stream_id: &str,
    ) -> Result<(), PlatformError> {
        let _: Value = enviar(
            self.http
                .post(self.url("liveBroadcasts/bind"))
                .bearer_auth(token)
                .query(&[
                    ("id", broadcast_id),
                    ("part", "id,contentDetails"),
                    ("streamId", stream_id),
                ]),
            3,
        )
        .await?;
        Ok(())
    }

    /// `liveBroadcasts.transition` para `live` ou `complete`. Repetir uma
    /// transição já feita (`redundantTransition`) conta como sucesso.
    pub async fn transicionar(
        &self,
        token: &str,
        broadcast_id: &str,
        estado: &str,
    ) -> Result<(), PlatformError> {
        let r: Result<Value, _> = enviar(
            self.http
                .post(self.url("liveBroadcasts/transition"))
                .bearer_auth(token)
                .query(&[
                    ("broadcastStatus", estado),
                    ("id", broadcast_id),
                    ("part", "id,status"),
                ]),
            3,
        )
        .await;
        match r {
            Ok(_) => Ok(()),
            Err(PlatformError::Api { motivo, .. }) if motivo == "redundantTransition" => Ok(()),
            Err(e) => Err(sem_sinal(e)),
        }
    }
}
