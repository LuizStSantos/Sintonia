// Regras do painel sem DOM (testadas com `node --test`, Node.js 24).
// As validações espelham as do servidor (src/agents/stream_metadata.rs e
// src/platforms/instagram.rs): o servidor continua sendo a palavra final.

/** Estado da live → rótulo e badge (mesmas classes do Sintonia). */
export const STATUS_LIVE = {
  scheduled: { rotulo: "Agendada", classe: "badge-blue" },
  ready: { rotulo: "Pronta", classe: "badge-green" },
  starting: { rotulo: "Liberando", classe: "badge-amber" },
  live: { rotulo: "No ar", classe: "badge-live" },
  ended: { rotulo: "Encerrada", classe: "badge-gray" },
  error: { rotulo: "Erro", classe: "badge-red" },
};

/** Estado do destino → rótulo e badge. */
export const STATUS_DESTINO = {
  pending: { rotulo: "Preparando", classe: "badge-gray" },
  ready: { rotulo: "Pronto", classe: "badge-green" },
  waiting_signal: { rotulo: "Aguardando sinal", classe: "badge-amber" },
  live: { rotulo: "No ar", classe: "badge-live" },
  manual: { rotulo: "Liberar no app", classe: "badge-purple" },
  ended: { rotulo: "Encerrado", classe: "badge-gray" },
  error: { rotulo: "Erro", classe: "badge-red" },
};

export const PLATAFORMAS = {
  youtube: "YouTube",
  facebook: "Facebook",
  instagram: "Instagram",
};

export const PRE_REQUISITO_INSTAGRAM =
  "O Instagram só entrega URL e Stream Key (Instagram Live Producer) para conta " +
  "PROFISSIONAL — Criador de Conteúdo ou Comercial — com a função de Live liberada.";

export function statusLive(s) {
  return STATUS_LIVE[s] ?? { rotulo: s ?? "—", classe: "badge-gray" };
}

export function statusDestino(s) {
  return STATUS_DESTINO[s] ?? { rotulo: s ?? "—", classe: "badge-gray" };
}

/** Ações disponíveis para a live em cada estado. */
export function acoes(status) {
  return {
    liberar: ["scheduled", "ready", "error"].includes(status),
    encerrar: ["scheduled", "ready", "starting", "live", "error"].includes(status),
    refazer: ["scheduled", "ready", "error"].includes(status),
  };
}

function contar(texto) {
  return [...(texto ?? "")].length;
}

/**
 * Valida o formulário de nova live. Devolve a lista de erros (vazia = ok).
 * @param {{title:string, description?:string, scheduledAt?:string, autoPublish?:boolean,
 *          youtube?:boolean, facebook?:boolean, instagram?:boolean,
 *          igUrl?:string, igKey?:string, contaInstagramOk?:boolean}} f
 */
export function validarLive(f) {
  const erros = [];
  const titulo = (f.title ?? "").trim();
  const n = contar(titulo);
  if (n === 0) erros.push("O título é obrigatório.");
  if (n > 100) erros.push("O título passa de 100 caracteres (limite do YouTube).");
  if (/[<>]/.test(titulo) || /[<>]/.test(f.description ?? ""))
    erros.push("Título e descrição não podem ter < ou > (o YouTube recusa).");
  if (contar(f.description) > 5000) erros.push("A descrição passa de 5000 caracteres.");
  if (f.autoPublish && !f.scheduledAt)
    erros.push("Liberação automática precisa de data e hora.");
  if (!f.youtube && !f.facebook && !f.instagram) erros.push("Escolha pelo menos um destino.");
  if (f.instagram) {
    if (!f.contaInstagramOk) erros.push(PRE_REQUISITO_INSTAGRAM + " Confirme a conta na aba Contas.");
    const url = (f.igUrl ?? "").trim();
    if (!url.startsWith("rtmps://"))
      erros.push("A URL do Instagram deve começar com rtmps:// (copie do Live Producer).");
    if (/\s/.test(url) || /\s/.test(f.igKey ?? ""))
      erros.push("URL e Stream Key do Instagram não podem ter espaços.");
  }
  return erros;
}

/** `datetime-local` (hora do computador) → ISO 8601 com fuso (UTC). */
export function localParaIso(valor) {
  if (!valor) return null;
  const d = new Date(valor);
  return Number.isNaN(d.getTime()) ? null : d.toISOString();
}

/** Corpo de `POST /api/lives` a partir do formulário. */
export function montarCorpo(f) {
  const platforms = [];
  if (f.youtube) platforms.push("youtube");
  if (f.facebook) platforms.push("facebook");
  const corpo = {
    title: (f.title ?? "").trim(),
    description: (f.description ?? "").trim(),
    platforms,
    auto_publish: Boolean(f.autoPublish),
  };
  const iso = localParaIso(f.scheduledAt);
  if (iso) corpo.scheduled_at = iso;
  if (f.privacy) corpo.privacy = f.privacy;
  if (f.instagram) corpo.instagram = { rtmp_url: (f.igUrl ?? "").trim(), stream_key: (f.igKey ?? "").trim() };
  return corpo;
}

/** Data/hora no formato do Brasil (dd/mm/aaaa hh:mm). */
export function formatarDataHora(iso, fuso) {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "—";
  return d.toLocaleString("pt-BR", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    timeZone: fuso,
  });
}

export function escapar(texto) {
  return String(texto ?? "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    '"': "&quot;",
    "'": "&#39;",
  })[c]);
}
