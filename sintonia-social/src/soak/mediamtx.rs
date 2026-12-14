//! Cliente da Control API do MediaMTX (v3) — usado SÓ no teste soak.
//!
//! - `/v3/paths/list`: saúde do servidor e quantos caminhos existem;
//! - `/v3/paths/get/{nome}`: se o encoder de teste está publicando ("ready");
//! - `/v3/rtmpconns/list` + `/v3/rtmpconns/kick/{id}`: derruba uma conexão
//!   RTMP de propósito (injeção de falha de rede no lado da ingestão).

use std::time::Duration;

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct MediaMtx {
    http: reqwest::Client,
    api: String,
}

impl MediaMtx {
    pub fn new(api: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .expect("cliente HTTP do MediaMTX");
        Self {
            http,
            api: api.trim_end_matches('/').to_string(),
        }
    }

    async fn get(&self, caminho: &str) -> anyhow::Result<Value> {
        let r = self
            .http
            .get(format!("{}{caminho}", self.api))
            .send()
            .await?;
        let status = r.status();
        let v: Value = r.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            anyhow::bail!("MediaMTX {caminho}: HTTP {status} {v}");
        }
        Ok(v)
    }

    /// Quantos caminhos o MediaMTX conhece (erro = servidor fora do ar).
    pub async fn saude(&self) -> anyhow::Result<u64> {
        let v = self.get("/v3/paths/list").await?;
        Ok(v["itemCount"]
            .as_u64()
            .unwrap_or_else(|| v["items"].as_array().map_or(0, |a| a.len() as u64)))
    }

    /// O caminho existe e tem publicador ativo?
    pub async fn caminho_pronto(&self, nome: &str) -> bool {
        match self.get(&format!("/v3/paths/get/{nome}")).await {
            Ok(v) => v["ready"].as_bool().unwrap_or(false),
            Err(_) => false,
        }
    }

    /// Derruba uma conexão RTMP qualquer. Devolve se derrubou alguma.
    pub async fn derrubar_uma_conexao_rtmp(&self) -> anyhow::Result<bool> {
        let v = self.get("/v3/rtmpconns/list").await?;
        let ids: Vec<String> = v["items"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|c| c["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if ids.is_empty() {
            return Ok(false);
        }
        let id = &ids[fastrand::usize(..ids.len())];
        let r = self
            .http
            .post(format!("{}/v3/rtmpconns/kick/{id}", self.api))
            .send()
            .await?;
        Ok(r.status().is_success())
    }
}

/// Caminho do MediaMTX a partir de servidor + chave (`rtmp://h:1935/rtmp/` +
/// `FB-1?x=y` → `rtmp/FB-1`).
pub fn caminho_de(servidor: &str, chave: &str) -> Option<String> {
    let sem_esquema = servidor.split_once("://")?.1;
    let caminho_servidor = sem_esquema.split_once('/').map_or("", |(_, c)| c);
    let chave = chave.split('?').next().unwrap_or_default();
    let c = format!("{}/{}", caminho_servidor.trim_matches('/'), chave);
    Some(c.trim_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caminho() {
        assert_eq!(
            caminho_de("rtmp://127.0.0.1:1935/rtmp/", "FB-9-0-sim?s_bl=1").as_deref(),
            Some("rtmp/FB-9-0-sim")
        );
        assert_eq!(
            caminho_de("rtmp://h:1935/youtube", "yt-1").as_deref(),
            Some("youtube/yt-1")
        );
        assert_eq!(caminho_de("rtmp://h", "k").as_deref(), Some("k"));
    }
}
