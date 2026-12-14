//! Instagram: não há API pública para criar a live. A URL e a Stream Key são
//! geradas no **Instagram Live Producer** (instagram.com → Criar → Live →
//! "Software de transmissão") e valem para aquela sessão.
//!
//! **Pré-requisito obrigatório:** conta PROFISSIONAL do Instagram (Criador de
//! Conteúdo ou Comercial) com o recurso de transmissão ao vivo liberado. Sem
//! isso o Live Producer não oferece a chave — e o sistema recusa o destino.

use crate::models::InstagramAccount;
use crate::util::separar_url_ingestao;

pub const TIPOS_CONTA: [&str; 2] = ["creator", "business"];

pub const MSG_PRE_REQUISITO: &str = "Instagram exige conta profissional (Criador de Conteúdo ou \
    Comercial) com a função de Live liberada. Confirme a conta na aba Contas antes de usar o \
    destino Instagram.";

/// Valida a conta cadastrada (pré-requisito).
pub fn validar_conta(conta: Option<&InstagramAccount>) -> Result<(), String> {
    let Some(c) = conta else {
        return Err(MSG_PRE_REQUISITO.into());
    };
    if !TIPOS_CONTA.contains(&c.account_type.as_str()) {
        return Err(format!(
            "tipo de conta do Instagram inválido ({}); use creator ou business. {MSG_PRE_REQUISITO}",
            c.account_type
        ));
    }
    if !c.live_enabled {
        return Err(MSG_PRE_REQUISITO.into());
    }
    Ok(())
}

/// Valida e normaliza o destino colado do Live Producer. Aceita URL e chave
/// separadas ou a URL completa (com a chave no fim) e chave vazia.
pub fn validar_destino(
    rtmp_url: &str,
    stream_key: &str,
    aceitar_rtmp_sem_tls: bool,
) -> Result<(String, String), String> {
    let url = rtmp_url.trim();
    let chave = stream_key.trim();
    let seguro = url.starts_with("rtmps://");
    let inseguro = url.starts_with("rtmp://");
    if !seguro && !(inseguro && aceitar_rtmp_sem_tls) {
        return Err(
            "a URL do Instagram deve começar com rtmps:// (copie do Instagram Live Producer)"
                .into(),
        );
    }
    if url.chars().any(char::is_whitespace) || chave.chars().any(char::is_whitespace) {
        return Err("URL e Stream Key do Instagram não podem ter espaços".into());
    }
    let (servidor, chave) = if chave.is_empty() {
        separar_url_ingestao(url)
            .ok_or("informe a Stream Key do Instagram (ou a URL completa com a chave no fim)")?
    } else {
        let servidor = if url.ends_with('/') {
            url.to_string()
        } else {
            format!("{url}/")
        };
        (servidor, chave.to_string())
    };
    if chave.len() < 8 {
        return Err("Stream Key do Instagram curta demais".into());
    }
    Ok((servidor, chave))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conta(tipo: &str, live: bool) -> InstagramAccount {
        InstagramAccount {
            username: "emissora".into(),
            account_type: tipo.into(),
            live_enabled: live,
            confirmed_at: None,
        }
    }

    #[test]
    fn conta_profissional_com_live_e_obrigatoria() {
        assert!(validar_conta(None).is_err());
        assert!(validar_conta(Some(&conta("personal", true))).is_err());
        assert!(validar_conta(Some(&conta("creator", false))).is_err());
        assert!(validar_conta(Some(&conta("creator", true))).is_ok());
        assert!(validar_conta(Some(&conta("business", true))).is_ok());
    }

    #[test]
    fn destino() {
        let (s, k) = validar_destino(
            "rtmps://edgetee-upload-gru1-1.xx.fbcdn.net:443/rtmp",
            "17912345678?s_bl=1&s_sw=0",
            false,
        )
        .unwrap();
        assert_eq!(s, "rtmps://edgetee-upload-gru1-1.xx.fbcdn.net:443/rtmp/");
        assert_eq!(k, "17912345678?s_bl=1&s_sw=0");

        let (_, k) = validar_destino(
            "rtmps://edgetee-upload.xx.fbcdn.net:443/rtmp/179123456?x=1",
            "",
            false,
        )
        .unwrap();
        assert_eq!(k, "179123456?x=1");

        assert!(validar_destino("rtmp://h/rtmp", "12345678", false).is_err());
        assert!(validar_destino("rtmp://h/rtmp", "12345678", true).is_ok());
        assert!(validar_destino("rtmps://h/rtmp", "curta", false).is_err());
        assert!(validar_destino("rtmps://h/rtmp", "com espaco 1", false).is_err());
    }
}
