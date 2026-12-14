//! Soak curto SEM MediaMTX (roda em qualquer sistema, no CI de cada PR).
//! O soak de verdade, com MediaMTX e ffmpeg, está em `.github/workflows/soak.yml`.
#![cfg(feature = "soak")]

use sintonia_social::soak::{SoakArgs, executar};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn soak_de_alguns_segundos_aprova() {
    let saida =
        std::env::temp_dir().join(format!("sintonia-soak-{}", uuid::Uuid::new_v4().simple()));
    let args = SoakArgs {
        minutos: 8.0 / 60.0,
        concorrencia: 3,
        pollers: 2,
        taxa_falha: 0.05,
        mediamtx_api: String::new(),
        intervalo: 2,
        saida: saida.clone(),
        ..SoakArgs::default()
    };
    let rel = executar(args).await.expect("soak");
    assert!(
        rel.aprovado,
        "motivos: {:?}\nerros: {:?}",
        rel.motivos, rel.ultimos_erros
    );
    assert!(rel.ciclos > 0);
    assert!(rel.latencia.amostras > 0);
    assert!(saida.join("relatorio.md").exists());
    assert!(saida.join("relatorio.json").exists());
    let _ = std::fs::remove_dir_all(saida);
}
