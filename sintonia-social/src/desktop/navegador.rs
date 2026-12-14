//! Janela de navegador própria para o Instagram.
//!
//! Abre o Chrome, o Edge (ou outro Chromium instalado) com um **perfil
//! separado** do Sintonia Social. O login do Instagram fica salvo nesse perfil
//! e não mistura com o navegador do dia a dia. Não há automação: quem aperta
//! "Transmitir ao vivo" é o operador. O app só abre a janela.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const INSTAGRAM: &str = "https://www.instagram.com/";

/// Variável opcional (arquivo de configuração) com o caminho do navegador.
pub const VARIAVEL: &str = "NAVEGADOR_INSTAGRAM";

/// Caminhos conhecidos do Chrome/Edge/Brave/Chromium neste sistema.
fn candidatos() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for base in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(b) = std::env::var_os(base) {
                let b = PathBuf::from(b);
                v.push(b.join(r"Google\Chrome\Application\chrome.exe"));
                v.push(b.join(r"Microsoft\Edge\Application\msedge.exe"));
                v.push(b.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
            }
        }
    } else if cfg!(target_os = "macos") {
        for app in [
            "Google Chrome.app/Contents/MacOS/Google Chrome",
            "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "Brave Browser.app/Contents/MacOS/Brave Browser",
            "Chromium.app/Contents/MacOS/Chromium",
        ] {
            v.push(Path::new("/Applications").join(app));
            if let Some(home) = std::env::var_os("HOME") {
                v.push(PathBuf::from(home).join("Applications").join(app));
            }
        }
    } else if let Some(caminho) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&caminho) {
            for nome in [
                "google-chrome",
                "google-chrome-stable",
                "microsoft-edge",
                "microsoft-edge-stable",
                "brave-browser",
                "chromium",
                "chromium-browser",
            ] {
                v.push(dir.join(nome));
            }
        }
    }
    v
}

/// O navegador a usar: o da variável `NAVEGADOR_INSTAGRAM`, se existir, ou o
/// primeiro Chromium encontrado.
pub fn encontrar() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(VARIAVEL).map(PathBuf::from)
        && p.is_file()
    {
        return Some(p);
    }
    candidatos().into_iter().find(|p| p.is_file())
}

/// Argumentos: janela de app (sem abas) com o perfil próprio.
pub fn argumentos(perfil: &Path, url: &str) -> Vec<String> {
    vec![
        format!("--user-data-dir={}", perfil.display()),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--window-size=1100,860".into(),
        format!("--app={url}"),
    ]
}

/// Abre a janela. `Ok(false)` = nenhum Chrome/Edge encontrado (quem chama
/// abre no navegador padrão).
pub fn abrir(perfil: &Path, url: &str) -> std::io::Result<bool> {
    let Some(exe) = encontrar() else {
        return Ok(false);
    };
    std::fs::create_dir_all(perfil)?;
    Command::new(exe)
        .args(argumentos(perfil, url))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(true)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn usa_perfil_proprio_e_janela_de_app() {
        let a = argumentos(Path::new("/tmp/perfil ig"), INSTAGRAM);
        assert!(a.contains(&"--user-data-dir=/tmp/perfil ig".to_string()));
        assert!(a.contains(&format!("--app={INSTAGRAM}")));
    }
}
