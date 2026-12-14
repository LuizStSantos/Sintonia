// Painel do Sintonia Social (sem build, sem dependências).
import {
  PLATAFORMAS,
  PRE_REQUISITO_INSTAGRAM,
  acoes,
  escapar,
  formatarDataHora,
  montarCorpo,
  statusDestino,
  statusLive,
  validarLive,
} from "/logica.js";

const CHAVE_TOKEN = "sintonia-social:token";
const $ = (id) => document.getElementById(id);
let contaInstagramOk = false;

// ------------------------------------------------------------ API ----
function token() {
  try { return localStorage.getItem(CHAVE_TOKEN) ?? ""; } catch { return ""; }
}

async function api(metodo, caminho, corpo) {
  const r = await fetch(caminho, {
    method: metodo,
    headers: {
      Authorization: `Bearer ${token()}`,
      ...(corpo ? { "Content-Type": "application/json" } : {}),
    },
    body: corpo ? JSON.stringify(corpo) : undefined,
  });
  if (r.status === 401) { mostrarLogin(); throw new Error("Sessão expirada: entre de novo."); }
  const txt = await r.text();
  const dados = txt ? JSON.parse(txt) : null;
  if (!r.ok) throw new Error(dados?.mensagem ?? `HTTP ${r.status}`);
  return dados;
}

function aviso(msg, falha = false) {
  const t = $("toast");
  t.textContent = msg;
  t.classList.toggle("falha", falha);
  t.hidden = false;
  clearTimeout(aviso.timer);
  aviso.timer = setTimeout(() => { t.hidden = true; }, 5000);
}

// ---------------------------------------------------------- login ----
function mostrarLogin() {
  $("app").hidden = true;
  $("tela-login").hidden = false;
}

$("form-login").addEventListener("submit", async (e) => {
  e.preventDefault();
  try { localStorage.setItem(CHAVE_TOKEN, $("login-token").value.trim()); } catch {}
  try {
    await api("GET", "/api/auth/status");
    iniciar();
  } catch (err) {
    $("login-erro").textContent = "Token recusado.";
    $("login-erro").hidden = false;
  }
});

$("btn-sair").addEventListener("click", () => {
  try { localStorage.removeItem(CHAVE_TOKEN); } catch {}
  mostrarLogin();
});

// ----------------------------------------------------- tema/relógio ----
function aplicarRotuloTema() {
  const claro = document.documentElement.getAttribute("data-theme") === "claro";
  $("btn-tema").textContent = claro ? "Tema escuro" : "Tema claro";
}
$("btn-tema").addEventListener("click", () => {
  const claro = document.documentElement.getAttribute("data-theme") === "claro";
  if (claro) document.documentElement.removeAttribute("data-theme");
  else document.documentElement.setAttribute("data-theme", "claro");
  try { localStorage.setItem("sintonia:theme", claro ? "padrao" : "claro"); } catch {}
  aplicarRotuloTema();
});
function relogio() {
  const d = new Date();
  $("relogio").textContent = d.toLocaleTimeString("pt-BR");
  $("data-hoje").textContent = d.toLocaleDateString("pt-BR", { weekday: "long", day: "2-digit", month: "long" });
}

// ------------------------------------------------------------ abas ----
document.querySelectorAll(".nav-item").forEach((b) =>
  b.addEventListener("click", () => abrirAba(b.dataset.aba)),
);
function abrirAba(aba) {
  document.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.aba === aba));
  document.querySelectorAll("[data-painel]").forEach((p) => { p.hidden = p.dataset.painel !== aba; });
  if (aba === "contas") carregarContas();
  if (aba === "soak") carregarSoak();
}

// ----------------------------------------------------------- lives ----
const badge = (s) => `<span class="badge ${s.classe}">${escapar(s.rotulo)}</span>`;

function linhaLive(l) {
  const a = acoes(l.status);
  const destinos = l.targets
    .map((t) => {
      const s = statusDestino(t.status);
      const dica = t.last_error ? ` title="${escapar(t.last_error)}"` : "";
      return `<span class="badge ${s.classe}"${dica}>${escapar(PLATAFORMAS[t.platform] ?? t.platform)} · ${escapar(s.rotulo)}</span>`;
    })
    .join("");
  const botoes = [
    a.liberar ? `<button class="btn-primary btn-sm" data-acao="go-live" data-id="${l.id}">Liberar agora</button>` : "",
    a.refazer && l.targets.some((t) => t.status === "error")
      ? `<button class="btn-ghost btn-sm" data-acao="prepare" data-id="${l.id}">Refazer destinos</button>` : "",
    a.encerrar ? `<button class="btn-ghost btn-sm danger" data-acao="end" data-id="${l.id}">Encerrar</button>` : "",
  ].join(" ");
  const auto = l.auto_publish ? " · automática" : "";
  return `<tr>
    <td class="title-cell">${escapar(l.title)}<small>${escapar(l.description).slice(0, 90)}</small></td>
    <td class="mono">${formatarDataHora(l.scheduled_at)}${auto}</td>
    <td>${badge(statusLive(l.status))}</td>
    <td><div class="destinos">${destinos}</div></td>
    <td><div class="row">${botoes}</div></td>
  </tr>`;
}

async function carregarLives() {
  try {
    const lives = await api("GET", "/api/lives?limit=100");
    $("lista-lives").innerHTML = lives.length
      ? lives.map(linhaLive).join("")
      : `<tr><td colspan="5" class="vazio">Nenhuma live ainda. Clique em “+ Nova live”.</td></tr>`;
  } catch (e) {
    if (!$("app").hidden) aviso(e.message, true);
  }
}

$("lista-lives").addEventListener("click", async (e) => {
  const b = e.target.closest("button[data-acao]");
  if (!b) return;
  if (b.dataset.acao === "end" && !confirm("Encerrar a transmissão em todas as plataformas?")) return;
  b.disabled = true;
  try {
    const l = await api("POST", `/api/lives/${b.dataset.id}/${b.dataset.acao}`);
    aviso(`“${l.title}”: ${statusLive(l.status).rotulo}`);
  } catch (err) {
    aviso(err.message, true);
  }
  carregarLives();
});

function lerFormulario() {
  return {
    title: $("f-title").value,
    description: $("f-description").value,
    scheduledAt: $("f-scheduled").value,
    autoPublish: $("f-auto").checked,
    privacy: $("f-privacy").value,
    youtube: $("f-youtube").checked,
    facebook: $("f-facebook").checked,
    instagram: $("f-instagram").checked,
    igUrl: $("f-ig-url").value,
    igKey: $("f-ig-key").value,
    contaInstagramOk,
  };
}

$("btn-nova").addEventListener("click", () => { $("form-live").hidden = false; $("f-title").focus(); });
$("btn-cancelar").addEventListener("click", () => { $("form-live").hidden = true; });
for (const [campo, max] of [["title", 100], ["description", 5000]]) {
  $(`f-${campo}`).addEventListener("input", (e) => { $(`c-${campo}`).textContent = `${[...e.target.value].length}/${max}`; });
}
$("f-instagram").addEventListener("change", (e) => { $("bloco-instagram").hidden = !e.target.checked; });
$("aviso-instagram").textContent = PRE_REQUISITO_INSTAGRAM;
$("aviso-ig-conta").textContent = PRE_REQUISITO_INSTAGRAM;

$("form-live").addEventListener("submit", async (e) => {
  e.preventDefault();
  const f = lerFormulario();
  const erros = validarLive(f);
  $("form-erros").hidden = erros.length === 0;
  $("form-erros").innerHTML = erros.map(escapar).join("<br>");
  if (erros.length) return;
  try {
    const l = await api("POST", "/api/lives", montarCorpo(f));
    aviso(`Live criada: ${statusLive(l.status).rotulo}`, l.status === "error");
    e.target.reset();
    $("bloco-instagram").hidden = true;
    $("form-live").hidden = true;
    carregarLives();
  } catch (err) {
    $("form-erros").textContent = err.message;
    $("form-erros").hidden = false;
  }
});

// ---------------------------------------------------------- contas ----
function cardConta(c) {
  const nome = PLATAFORMAS[c.platform];
  const estado = !c.configurado
    ? badge({ rotulo: "Não configurado no .env", classe: "badge-gray" })
    : c.precisa_reconectar
      ? badge({ rotulo: "Reconectar", classe: "badge-amber" })
      : c.conectado
        ? badge({ rotulo: "Conectado", classe: "badge-green" })
        : badge({ rotulo: "Desconectado", classe: "badge-red" });
  const validade = c.expires_at ? `<p>Token vale até <span class="mono">${formatarDataHora(c.expires_at)}</span> (renovado sozinho).</p>` : "";
  const user = c.user_token_expires_at ? `<p>Login da Meta vale até <span class="mono">${formatarDataHora(c.user_token_expires_at)}</span>.</p>` : "";
  const erro = c.last_error ? `<div class="erro">${escapar(c.last_error)}</div>` : "";
  const extra = c.platform === "youtube" && c.conectado
    ? `<button class="btn-ghost btn-sm" data-conta="refresh">Renovar token agora</button>` : "";
  return `<h2>${nome} ${estado}</h2>
    ${c.conta ? `<p>Conta: <strong>${escapar(c.conta)}</strong></p>` : ""}${validade}${user}${erro}
    <div class="row" style="margin-top:10px">
      <button class="btn-primary btn-sm" data-conta="conectar" data-p="${c.platform}" ${c.configurado ? "" : "disabled"}>
        ${c.conectado ? "Conectar de novo" : "Conectar"}</button>
      ${extra}
      ${c.conectado ? `<button class="btn-ghost btn-sm danger" data-conta="sair" data-p="${c.platform}">Desconectar</button>` : ""}
    </div>`;
}

async function carregarContas() {
  try {
    const s = await api("GET", "/api/auth/status");
    for (const c of s.contas) $(`card-${c.platform}`).innerHTML = cardConta(c);
    contaInstagramOk = Boolean(s.instagram?.live_enabled);
    if (s.instagram) {
      $("ig-username").value = s.instagram.username;
      $("ig-tipo").value = s.instagram.account_type;
      $("ig-live").checked = s.instagram.live_enabled;
    }
    $("ig-status").innerHTML = contaInstagramOk
      ? badge({ rotulo: "Pré-requisito confirmado", classe: "badge-green" })
      : badge({ rotulo: "Pré-requisito pendente", classe: "badge-amber" });
    const st = await api("GET", "/api/youtube/stream");
    $("card-stream").innerHTML = `<h2>Stream fixo do YouTube</h2>
      ${st ? `<p>ID <span class="mono">${escapar(st.stream_id)}</span> · chave <span class="mono">${escapar(st.stream_name)}</span></p>
        <p class="mono">${escapar(st.rtmps_ingestion_address ?? st.ingestion_address)}</p>`
        : "<p>Ainda não criado — é criado sozinho na primeira live com YouTube.</p>"}
      <button class="btn-ghost btn-sm" data-conta="stream">Criar / conferir agora</button>`;
  } catch (e) {
    aviso(e.message, true);
  }
}

document.querySelector('[data-painel="contas"]').addEventListener("click", async (e) => {
  const b = e.target.closest("button[data-conta]");
  if (!b) return;
  try {
    if (b.dataset.conta === "conectar") {
      const { url } = await api("POST", `/api/auth/${b.dataset.p}/url`);
      window.location.href = url;
      return;
    }
    if (b.dataset.conta === "sair") await api("DELETE", `/api/auth/${b.dataset.p}`);
    if (b.dataset.conta === "refresh") await api("POST", "/api/auth/youtube/refresh");
    if (b.dataset.conta === "stream") await api("POST", "/api/youtube/stream");
    aviso("Pronto.");
  } catch (err) {
    aviso(err.message, true);
  }
  carregarContas();
});

$("form-instagram").addEventListener("submit", async (e) => {
  e.preventDefault();
  try {
    await api("PUT", "/api/instagram/conta", {
      username: $("ig-username").value,
      account_type: $("ig-tipo").value,
      live_enabled: $("ig-live").checked,
    });
    aviso("Conta do Instagram salva.");
  } catch (err) {
    aviso(err.message, true);
  }
  carregarContas();
});

// ------------------------------------------------------------ soak ----
async function carregarSoak() {
  try {
    const s = await api("GET", "/api/soak/status");
    const r = s.atual ?? s.ultima_execucao?.report;
    if (!r) {
      $("soak-cards").innerHTML = `<div class="card"><p>Nenhum soak registrado neste banco.</p></div>`;
      return;
    }
    const lat = r.latencia ?? r.total ?? {};
    const itens = [
      ["Resultado", r.aprovado === undefined ? (s.ativo ? "Rodando" : "—") : r.aprovado ? "Aprovado" : "Reprovado"],
      ["Ciclos", r.ciclos],
      ["Requisições", r.requisicoes],
      ["Erros inesperados", r.erros_inesperados],
      ["p95", `${(lat.p95_ms ?? 0).toFixed(1)} ms`],
      ["p99", `${(lat.p99_ms ?? 0).toFixed(1)} ms`],
    ];
    $("soak-cards").innerHTML = itens
      .map(([k, v]) => `<div class="card"><div class="stat-label">${k}</div><div class="stat-value">${escapar(v)}</div></div>`)
      .join("");
  } catch (e) {
    aviso(e.message, true);
  }
}

// ---------------------------------------------------------- início ----
let iniciado = false;
function iniciar() {
  $("tela-login").hidden = true;
  $("app").hidden = false;
  $("exemplo-curl").textContent =
    `curl -s -H "X-API-Key: $ENCODER_API_KEY" ${location.origin}/api/encoder/active-targets`;
  aplicarRotuloTema();
  carregarLives();
  if (iniciado) return;
  iniciado = true;
  relogio();
  setInterval(relogio, 1000);
  setInterval(() => { if (!$("app").hidden) carregarLives(); }, 5000);
}

if (token()) {
  api("GET", "/api/auth/status").then(iniciar).catch(mostrarLogin);
} else {
  mostrarLogin();
}
