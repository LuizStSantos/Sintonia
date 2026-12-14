//! Métricas do soak: latência (HdrHistogram), contadores e uso do processo.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use hdrhistogram::Histogram;
use serde::Serialize;

/// Como uma operação terminou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Classe {
    Ok,
    /// Falha da plataforma (502 `falha_plataforma`): esperada com injeção de falhas.
    Plataforma,
    /// Qualquer outra coisa (5xx interno, 4xx inesperado, timeout, conexão): reprova.
    Inesperado,
}

#[derive(Debug)]
pub struct Metricas {
    total: Mutex<Histogram<u64>>,
    janela: Mutex<Histogram<u64>>,
    pub ciclos: AtomicU64,
    pub requisicoes: AtomicU64,
    pub ok: AtomicU64,
    pub erros_plataforma: AtomicU64,
    pub erros_inesperados: AtomicU64,
    pub mediamtx_ok: AtomicU64,
    pub mediamtx_falhas: AtomicU64,
    pub publicacoes_ok: AtomicU64,
    pub publicacoes_falhas: AtomicU64,
    pub kicks: AtomicU64,
    ultimos_erros: Mutex<VecDeque<String>>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Percentis {
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub amostras: u64,
}

fn novo_hist() -> Histogram<u64> {
    // 1 µs a 120 s, 3 dígitos significativos.
    Histogram::new_with_bounds(1, 120_000_000, 3).expect("limites do histograma")
}

fn percentis(h: &Histogram<u64>) -> Percentis {
    if h.is_empty() {
        return Percentis::default();
    }
    let ms = |us: u64| us as f64 / 1000.0;
    Percentis {
        p50_ms: ms(h.value_at_quantile(0.50)),
        p95_ms: ms(h.value_at_quantile(0.95)),
        p99_ms: ms(h.value_at_quantile(0.99)),
        max_ms: ms(h.max()),
        amostras: h.len(),
    }
}

impl Default for Metricas {
    fn default() -> Self {
        Self {
            total: Mutex::new(novo_hist()),
            janela: Mutex::new(novo_hist()),
            ciclos: AtomicU64::default(),
            requisicoes: AtomicU64::default(),
            ok: AtomicU64::default(),
            erros_plataforma: AtomicU64::default(),
            erros_inesperados: AtomicU64::default(),
            mediamtx_ok: AtomicU64::default(),
            mediamtx_falhas: AtomicU64::default(),
            publicacoes_ok: AtomicU64::default(),
            publicacoes_falhas: AtomicU64::default(),
            kicks: AtomicU64::default(),
            ultimos_erros: Mutex::default(),
        }
    }
}

impl Metricas {
    pub fn registrar(&self, dur: Duration, classe: Classe, contexto: impl FnOnce() -> String) {
        let us = (dur.as_micros() as u64).clamp(1, 120_000_000);
        let _ = self.total.lock().expect("trava").record(us);
        let _ = self.janela.lock().expect("trava").record(us);
        self.requisicoes.fetch_add(1, Ordering::Relaxed);
        let c = match classe {
            Classe::Ok => &self.ok,
            Classe::Plataforma => &self.erros_plataforma,
            Classe::Inesperado => &self.erros_inesperados,
        };
        c.fetch_add(1, Ordering::Relaxed);
        if classe == Classe::Inesperado {
            let msg = contexto();
            tracing::warn!("soak: erro inesperado: {msg}");
            let mut u = self.ultimos_erros.lock().expect("trava");
            if u.len() >= 20 {
                u.pop_front();
            }
            u.push_back(msg);
        }
    }

    pub fn total(&self) -> Percentis {
        percentis(&self.total.lock().expect("trava"))
    }

    /// Percentis desde o último retrato (e zera a janela).
    pub fn fechar_janela(&self) -> Percentis {
        let mut j = self.janela.lock().expect("trava");
        let p = percentis(&j);
        j.reset();
        p
    }

    pub fn ultimos_erros(&self) -> Vec<String> {
        self.ultimos_erros
            .lock()
            .expect("trava")
            .iter()
            .cloned()
            .collect()
    }

    pub fn n(&self, c: &AtomicU64) -> u64 {
        c.load(Ordering::Relaxed)
    }
}

/// Memória (RSS) e CPU do próprio processo — igual em Windows, macOS e Linux.
#[derive(Debug)]
pub struct Processo {
    sys: Option<sysinfo::System>,
    pid: Option<sysinfo::Pid>,
}

impl Processo {
    pub fn new() -> Self {
        Self {
            sys: sysinfo::System::new().ok(),
            pid: sysinfo::get_current_pid().ok(),
        }
    }

    /// (RSS em bytes, CPU em %). `None` se o sistema não informar.
    pub fn medir(&mut self) -> (Option<u64>, Option<f32>) {
        let (Some(sys), Some(pid)) = (self.sys.as_mut(), self.pid) else {
            return (None, None);
        };
        sys.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::Some(&[pid]),
            false,
            sysinfo::ProcessRefreshKind::nothing()
                .with_memory()
                .with_cpu(),
        );
        match sys.process(pid) {
            Some(p) => (Some(p.memory()), Some(p.cpu_usage())),
            None => (None, None),
        }
    }
}

impl Default for Processo {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentis_e_contadores() {
        let m = Metricas::default();
        for ms in 1..=100u64 {
            m.registrar(Duration::from_millis(ms), Classe::Ok, String::new);
        }
        m.registrar(Duration::from_millis(5), Classe::Plataforma, String::new);
        m.registrar(Duration::from_millis(5), Classe::Inesperado, || "x".into());
        let p = m.total();
        assert!((49.0..=52.0).contains(&p.p50_ms), "p50 {}", p.p50_ms);
        assert!((94.0..=97.0).contains(&p.p95_ms), "p95 {}", p.p95_ms);
        assert!(p.max_ms >= 99.0);
        assert_eq!(m.n(&m.requisicoes), 102);
        assert_eq!(m.n(&m.erros_inesperados), 1);
        assert_eq!(m.ultimos_erros(), vec!["x".to_string()]);
        assert_eq!(m.fechar_janela().amostras, 102);
        assert_eq!(m.fechar_janela().amostras, 0);
    }

    #[test]
    fn processo_mede_alguma_coisa() {
        let (rss, _) = Processo::new().medir();
        if let Some(r) = rss {
            assert!(r > 0);
        }
    }
}
