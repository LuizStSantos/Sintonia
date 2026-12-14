//! Conexão com o SQLite e migrações (embutidas no executável).

use std::str::FromStr;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

/// Abre (criando se preciso) o banco e aplica as migrações de `migrations/`.
///
/// `sqlite::memory:` usa uma conexão só (cada conexão em memória seria um
/// banco diferente) — é o que os testes usam.
pub async fn conectar(url: &str) -> anyhow::Result<SqlitePool> {
    let memoria = url.contains(":memory:");
    let mut opcoes = SqliteConnectOptions::from_str(url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(10));
    if !memoria {
        opcoes = opcoes
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal);
    }
    let pool = SqlitePoolOptions::new()
        .max_connections(if memoria { 1 } else { 8 })
        .connect_with(opcoes)
        .await?;
    migrar(&pool).await?;
    Ok(pool)
}

pub async fn migrar(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}
