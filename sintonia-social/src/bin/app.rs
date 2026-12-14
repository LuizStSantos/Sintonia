//! Sintonia Social — app com janela (Windows, macOS e Linux).
//!
//! Dois cliques e abre: sobe a API do encoder e mostra a operação.
//! O servidor sem janela é o executável `sintonia-social-servidor`.

// Sem janela de console no Windows (só no build de release).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    sintonia_social::desktop::executar()
}
