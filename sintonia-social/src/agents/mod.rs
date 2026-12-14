//! Agentes do Sintonia Social. Cada agente é um `struct` barato de clonar,
//! com os métodos chamados pela API e (quando faz sentido) um laço em
//! segundo plano (`iniciar`) que roda até o sinal de parada.
//!
//! | Agente | Papel |
//! | --- | --- |
//! | [`AuthTokenAgent`] | login salvo e renovação de tokens |
//! | [`StreamMetadataAgent`] | lives, stream fixo do YouTube, live do Facebook, destino do Instagram |
//! | [`SchedulerGoLiveAgent`] | liberação no horário / manual e encerramento; cria as lives dos programas semanais ([`recorrencia`]) |
//! | `SoakTestAgent` (feature `soak`) | teste de longa duração com o MediaMTX |
//!
//! O `TestRunnerAgent` é a suíte em `tests/` + os testes de unidade de cada
//! módulo, rodada pelo GitHub Actions (`cargo test`).

pub mod auth_token;
pub mod recorrencia;
pub mod scheduler_golive;
pub mod stream_metadata;

pub use auth_token::AuthTokenAgent;
pub use scheduler_golive::{Origem, SchedulerGoLiveAgent};
pub use stream_metadata::StreamMetadataAgent;
