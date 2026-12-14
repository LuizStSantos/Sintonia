//! Pastas e configuração do app desktop.
//!
//! O app não depende de `.env` na pasta atual (dois cliques no executável não
//! têm "pasta atual" previsível). Tudo fica na pasta de configuração do
//! usuário, num arquivo `sintonia-social.env` com o mesmo formato do
//! `.env.example`:
//!
//! | Sistema | Pasta de configuração |
//! | --- | --- |
//! | Windows | `%APPDATA%\Sintonia\Sintonia-Social\config` |
//! | macOS | `~/Library/Application Support/br.Sintonia.Sintonia-Social` |
//! | Linux | `~/.config/sintonia-social` |
//!
//! Na primeira abertura o app cria o arquivo com `ADMIN_TOKEN` e
//! `ENCODER_API_KEY` aleatórios. O banco SQLite fica na pasta de dados.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::Context;
use directories::ProjectDirs;

use crate::config::Config;

pub const ARQUIVO_ENV: &str = "sintonia-social.env";
pub const ARQUIVO_BANCO: &str = "sintonia-social.db";
pub const ARQUIVO_LOG: &str = "sintonia-social.log";

/// Pastas do app no sistema do usuário.
#[derive(Debug, Clone)]
pub struct Pastas {
    pub config: PathBuf,
    pub dados: PathBuf,
}

impl Pastas {
    pub fn do_sistema() -> anyhow::Result<Self> {
        let p = ProjectDirs::from("br", "Sintonia", "Sintonia-Social")
            .context("não encontrei a pasta do usuário para guardar a configuração")?;
        Ok(Self {
            config: p.config_dir().to_path_buf(),
            dados: p.data_dir().to_path_buf(),
        })
    }

    pub fn criar(&self) -> io::Result<()> {
        fs::create_dir_all(&self.config)?;
        fs::create_dir_all(&self.dados)
    }

    pub fn arquivo_env(&self) -> PathBuf {
        self.config.join(ARQUIVO_ENV)
    }
    pub fn banco(&self) -> PathBuf {
        self.dados.join(ARQUIVO_BANCO)
    }
    pub fn log(&self) -> PathBuf {
        self.dados.join(ARQUIVO_LOG)
    }
    /// Perfil do navegador próprio do Instagram (login salvo).
    pub fn perfil_instagram(&self) -> PathBuf {
        self.dados.join("navegador-instagram")
    }
}

/// Chave aleatória de 64 caracteres hexadecimais.
pub fn nova_chave() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

/// Lê `CHAVE=valor` (ignora comentários e linhas em branco; tira aspas).
pub fn ler_env(caminho: &Path) -> Vec<(String, String)> {
    let Ok(texto) = fs::read_to_string(caminho) else {
        return Vec::new();
    };
    texto
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let l = l.strip_prefix("export ").unwrap_or(l);
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_string(), desaspar(v.trim())))
        })
        .collect()
}

pub fn valor(env: &[(String, String)], chave: &str) -> Option<String> {
    env.iter()
        .rev()
        .find(|(k, _)| k == chave)
        .map(|(_, v)| v.clone())
        .filter(|v| !v.is_empty())
}

fn desaspar(v: &str) -> String {
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].replace("\\\"", "\"");
        }
    }
    v.to_string()
}

fn aspar(v: &str) -> String {
    if v.is_empty()
        || v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:/@+".contains(c))
    {
        v.to_string()
    } else {
        format!("\"{}\"", v.replace('"', "\\\""))
    }
}

/// Grava as chaves no arquivo, mantendo as outras linhas e comentários.
/// Valor vazio apaga a linha da chave.
pub fn gravar_chaves(caminho: &Path, novas: &[(&str, &str)]) -> io::Result<()> {
    let texto = fs::read_to_string(caminho).unwrap_or_default();
    let mut linhas: Vec<String> = Vec::new();
    let mut feitas = vec![false; novas.len()];
    for l in texto.lines() {
        let chave = l
            .trim()
            .strip_prefix("export ")
            .unwrap_or(l.trim())
            .split_once('=')
            .map(|(k, _)| k.trim().to_string());
        match chave.and_then(|k| novas.iter().position(|(n, _)| *n == k)) {
            Some(i) => {
                if !feitas[i] && !novas[i].1.trim().is_empty() {
                    linhas.push(format!("{}={}", novas[i].0, aspar(novas[i].1.trim())));
                }
                feitas[i] = true;
            }
            None => linhas.push(l.to_string()),
        }
    }
    for (i, (k, v)) in novas.iter().enumerate() {
        if !feitas[i] && !v.trim().is_empty() {
            linhas.push(format!("{k}={}", aspar(v.trim())));
        }
    }
    let mut saida = linhas.join("\n");
    saida.push('\n');
    fs::write(caminho, saida)
}

const CABECALHO: &str = "\
# Sintonia Social — configuração do app desktop.
# Mesmo formato do .env.example. Edite pela aba Configurações do app ou aqui
# (feche e abra o app para aplicar).
";

/// Garante o arquivo de configuração (cria as chaves na primeira vez), carrega
/// no ambiente do processo e monta a [`Config`].
///
/// Chame **antes** de criar o runtime do tokio (ainda com uma thread só).
pub fn preparar(pastas: &Pastas) -> anyhow::Result<Config> {
    pastas
        .criar()
        .context("não consegui criar as pastas do app")?;
    let arquivo = pastas.arquivo_env();
    if !arquivo.exists() {
        fs::write(&arquivo, CABECALHO)
            .with_context(|| format!("não consegui criar {}", arquivo.display()))?;
    }
    let env = ler_env(&arquivo);
    let mut faltando: Vec<(&str, String)> = Vec::new();
    for k in ["ADMIN_TOKEN", "ENCODER_API_KEY"] {
        if valor(&env, k).is_none() {
            faltando.push((k, nova_chave()));
        }
    }
    if !faltando.is_empty() {
        let pares: Vec<(&str, &str)> = faltando.iter().map(|(k, v)| (*k, v.as_str())).collect();
        gravar_chaves(&arquivo, &pares)
            .with_context(|| format!("não consegui gravar {}", arquivo.display()))?;
    }
    // Variáveis já definidas no ambiente têm prioridade sobre o arquivo.
    dotenvy::from_path(&arquivo)
        .with_context(|| format!("arquivo de configuração inválido: {}", arquivo.display()))?;
    Config::from_env()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn grava_e_le_mantendo_comentarios() {
        let dir = std::env::temp_dir().join(format!("sintonia-social-{}", nova_chave()));
        fs::create_dir_all(&dir).unwrap();
        let arq = dir.join(ARQUIVO_ENV);
        fs::write(&arq, "# comentário\nA=1\nB=\"com espaço\"\n").unwrap();
        gravar_chaves(&arq, &[("A", "2"), ("C", "x y"), ("B", "")]).unwrap();
        let texto = fs::read_to_string(&arq).unwrap();
        assert!(texto.starts_with("# comentário\n"));
        let env = ler_env(&arq);
        assert_eq!(valor(&env, "A").as_deref(), Some("2"));
        assert_eq!(valor(&env, "B"), None);
        assert_eq!(valor(&env, "C").as_deref(), Some("x y"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn chave_tem_64_hex() {
        let c = nova_chave();
        assert_eq!(c.len(), 64);
        assert!(c.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
