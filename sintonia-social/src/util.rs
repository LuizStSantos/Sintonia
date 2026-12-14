//! Funções pequenas usadas em vários lugares.

use chrono::{DateTime, Timelike, Utc};

/// Agora, sem frações de segundo (todas as datas gravadas ficam no mesmo
/// formato e a comparação por texto no SQLite funciona).
pub fn agora() -> DateTime<Utc> {
    trunc(Utc::now())
}

pub fn trunc(d: DateTime<Utc>) -> DateTime<Utc> {
    d.with_nanosecond(0).unwrap_or(d)
}

/// Comparação em tempo constante (tokens e chaves de API).
pub fn segredo_igual(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Mostra só o final de uma chave: `••••••a1b2`.
pub fn mascarar(chave: &str) -> String {
    let n = chave.chars().count();
    if n <= 4 {
        return "••••".into();
    }
    let fim: String = chave.chars().skip(n - 4).collect();
    format!("••••••{fim}")
}

/// Separa uma URL completa de ingestão (`rtmps://host:443/rtmp/CHAVE?x=y`) em
/// servidor (`rtmps://host:443/rtmp/`) e Stream Key (`CHAVE?x=y`), como os
/// softwares de transmissão esperam. Usado no `secure_stream_url` do Facebook
/// e no que o usuário cola do Instagram Live Producer.
pub fn separar_url_ingestao(url: &str) -> Option<(String, String)> {
    let esquema_fim = url.find("://")? + 3;
    if let Some(pos) = url.find("/rtmp/") {
        let corte = pos + "/rtmp/".len();
        let chave = &url[corte..];
        if !chave.is_empty() {
            return Some((url[..corte].to_string(), chave.to_string()));
        }
        return None;
    }
    let pos = url.rfind('/')?;
    if pos < esquema_fim || pos + 1 >= url.len() {
        return None;
    }
    Some((url[..=pos].to_string(), url[pos + 1..].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segredo() {
        assert!(segredo_igual("abc", "abc"));
        assert!(!segredo_igual("abc", "abd"));
        assert!(!segredo_igual("abc", "abcd"));
    }

    #[test]
    fn mascara() {
        assert_eq!(mascarar("abcdefgh1234"), "••••••1234");
        assert_eq!(mascarar("abc"), "••••");
    }

    #[test]
    fn separa_url_do_facebook() {
        let (s, k) =
            separar_url_ingestao("rtmps://live-api-s.facebook.com:443/rtmp/FB-123-0-Ab?s_bl=1&a=b")
                .unwrap();
        assert_eq!(s, "rtmps://live-api-s.facebook.com:443/rtmp/");
        assert_eq!(k, "FB-123-0-Ab?s_bl=1&a=b");
    }

    #[test]
    fn separa_url_generica() {
        let (s, k) = separar_url_ingestao("rtmp://127.0.0.1:1935/soak/chave1").unwrap();
        assert_eq!(s, "rtmp://127.0.0.1:1935/soak/");
        assert_eq!(k, "chave1");
        assert!(separar_url_ingestao("rtmp://host").is_none());
        assert!(separar_url_ingestao("sem-esquema/x").is_none());
        assert!(separar_url_ingestao("rtmps://h/rtmp/").is_none());
    }
}
