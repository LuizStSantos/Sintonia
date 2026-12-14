//! No Windows, embute no `.exe` o ícone do Sintonia e os dados do programa
//! (nome, versão), que aparecem no Explorador e na barra de tarefas. Mesmo
//! padrão do Sintonia Teleprompter. Nos outros sistemas não faz nada.

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets/icones/sintonia.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let versao = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let numeros: Vec<String> = versao
        .split(['.', '-'])
        .take(3)
        .map(|p| p.parse::<u32>().unwrap_or(0).to_string())
        .chain(std::iter::repeat("0".to_string()))
        .take(4)
        .collect();
    let virgulas = numeros.join(",");
    let icone = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
        .join("assets/icones/sintonia.ico")
        .to_string_lossy()
        .replace('\\', "/");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{icone}"
1 VERSIONINFO
FILEVERSION {virgulas}
PRODUCTVERSION {virgulas}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041604B0"
    BEGIN
      VALUE "CompanyName", "Sintonia"
      VALUE "FileDescription", "Sintonia Social"
      VALUE "FileVersion", "{versao}"
      VALUE "InternalName", "sintonia-social"
      VALUE "OriginalFilename", "Sintonia Social.exe"
      VALUE "ProductName", "Sintonia Social"
      VALUE "ProductVersion", "{versao}"
      VALUE "LegalCopyright", "Sintonia"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0416, 1200
  END
END
"#
    );
    let saida = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("sintonia-social.rc");
    fs::write(&saida, rc).expect("gravar .rc");
    embed_resource::compile(&saida, embed_resource::NONE)
        .manifest_optional()
        .expect("embutir ícone e versão no .exe");
}
