// Gera as imagens do README (docs/images/*.png) a partir do sistema de
// verdade, com dados fictícios de uma "TV Exemplo".
//
// Sobe um servidor Sintonia DESCARTÁVEL (banco novo numa pasta temporária,
// só em 127.0.0.1), cadastra os dados de exemplo pela própria API, tira as
// fotos com o Chromium do Playwright e desliga tudo. Nunca toca no banco de
// produção nem em outro servidor.
//
// Uso (na raiz do repositório):
//   npm ci --prefix client && npm ci --prefix server
//   npm run build --prefix client
//   node qa/screenshots/gerar.mjs            # todas as telas
//   node qa/screenshots/gerar.mjs --so opec,programas
//
// Precisa do pacote `playwright` com um Chromium instalado (ou use
// --chromium /caminho/do/chromium).
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const raiz = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const args0 = process.argv.slice(2);
const opcao0 = (nome) => { const i = args0.indexOf(`--${nome}`); return i >= 0 ? args0[i + 1] : ""; };
// --tema claro: tira as fotos no tema claro; --saida <pasta>: grava em outra
// pasta (ex.: para conferir sem trocar as imagens do README).
const temaClaro = opcao0("tema") === "claro";
const saida = opcao0("saida") ? path.resolve(opcao0("saida")) : path.join(raiz, "docs", "images");
const args = process.argv.slice(2);
const opcao = (nome, padrao) => { const i = args.indexOf(`--${nome}`); return i >= 0 ? args[i + 1] : padrao; };
const so = opcao("so", "").split(",").filter(Boolean);
const porta = Number(opcao("porta", "3917"));
const base = `http://127.0.0.1:${porta}`;
const LARGURA = 1440, ALTURA = 900;

if (!fs.existsSync(path.join(raiz, "client", "dist", "index.html"))) {
  console.error("Falta o front-end compilado: rode `npm run build --prefix client` antes.");
  process.exit(1);
}

// ---------- datas relativas a hoje (as fotos sempre parecem "atuais") ----------
const pad = (n) => String(n).padStart(2, "0");
const iso = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const hoje = new Date();
const hojeISO = iso(hoje);
const mesPI = new Date(hoje.getFullYear(), hoje.getMonth(), 1); // a P.I. é do mês atual
const diaPI = (n) => iso(new Date(mesPI.getFullYear(), mesPI.getMonth(), n));
const diasMes = new Date(mesPI.getFullYear(), mesPI.getMonth() + 1, 0).getDate();
const somarDias = (n) => { const d = new Date(hoje); d.setDate(d.getDate() + n); return iso(d); };

// ---------- servidor descartável ----------
const pasta = fs.mkdtempSync(path.join(os.tmpdir(), "sintonia-fotos-"));
const servidor = spawn(process.execPath, ["index.js"], {
  cwd: path.join(raiz, "server"),
  env: { ...process.env, DB_PATH: path.join(pasta, "demo.db"), PORT: String(porta), JWT_SECRET: "demo-fotos-" + Date.now(), TZ: "America/Sao_Paulo", SMTP_HOST: "" },
  stdio: ["ignore", "pipe", "pipe"],
});
let logServidor = "";
servidor.stdout.on("data", (d) => { logServidor += d; });
servidor.stderr.on("data", (d) => { logServidor += d; });
const encerrar = () => { try { servidor.kill(); } catch { /* já saiu */ } fs.rmSync(pasta, { recursive: true, force: true }); };
process.on("exit", encerrar);

const esperar = (ms) => new Promise((r) => setTimeout(r, ms));
async function esperarServidor() {
  for (let i = 0; i < 100; i++) {
    try { const r = await fetch(`${base}/api/auth/me`); if (r.status === 401 || r.ok) return; } catch { /* subindo */ }
    await esperar(150);
  }
  throw new Error("O servidor de demonstração não subiu:\n" + logServidor);
}

// ---------- API ----------
let cookie = "";
async function api(metodo, rota, corpo) {
  const r = await fetch(base + rota, {
    method: metodo,
    headers: { "Content-Type": "application/json", Cookie: cookie },
    body: corpo ? JSON.stringify(corpo) : undefined,
  });
  const sc = r.headers.get("set-cookie");
  if (sc) cookie = sc.split(";")[0];
  if (!r.ok && r.status !== 204) throw new Error(`${metodo} ${rota}: ${r.status} ${await r.text()}`);
  return r.status === 204 ? null : r.json();
}

async function limpar(colecao) {
  for (const item of await api("GET", `/api/${colecao}`)) await api("DELETE", `/api/${colecao}/${item.id}`);
}

async function semear() {
  await api("POST", "/api/auth/login", { username: "admin", password: "admin123" });
  for (const c of ["programas", "opec", "espelho", "materias", "clientesFornecedores"]) await limpar(c);

  const programas = [
    { id: "p-jmd", nome: "Jornal do Meio-Dia", sigla: "JMD", cor: "#E4372B", descricao: "Telejornal local", diasSemana: ["seg", "ter", "qua", "qui", "sex"], horarios: ["12:00"] },
    { id: "p-cafo", nome: "Campo em Foco", sigla: "CAFO", cor: "#4CAF6D", descricao: "Agronegócio da região", diasSemana: ["seg", "ter", "qua", "qui", "sex", "sab"], horarios: ["06:30", "19:00"] },
    { id: "p-doru", nome: "Domingo Rural", sigla: "DORU", cor: "#E8A93A", descricao: "Edição de domingo", diasSemana: ["dom"], horarios: ["08:00"] },
    { id: "p-esp", nome: "Esporte Total", sigla: "ESPT", cor: "", descricao: "Cor automática (pela sigla)", diasSemana: ["sab"], horarios: ["13:00"] },
  ];
  for (const p of programas) await api("POST", "/api/programas", p);

  // A P.I. de exemplo: três peças, datas diferentes em cada programa —
  // a peça A não vai em toda sexta, só nas sextas marcadas.
  const grade = {
    CAFO: { 4: "A", 5: "A", 7: "A", 9: "C", 11: "C", 15: "B", 17: "A", 20: "B", 22: "A", 23: "A", 24: "C", 25: "C", 27: "B", 28: "C", 29: "B", 30: "B", 31: "C" },
    DORU: { 6: "A", 13: "A" },
  };
  const pecas = { A: "Natal", B: "Réveillon", C: "Fim de ano" };
  for (const [programa, dias] of Object.entries(grade)) {
    for (const [letra, titulo] of Object.entries(pecas)) {
      const datas = Object.entries(dias).filter(([n, v]) => v === letra && Number(n) <= diasMes).map(([n]) => diaPI(Number(n))).sort();
      if (!datas.length) continue;
      await api("POST", "/api/opec", {
        nomeVT: `Prefeitura Exemplo — ${titulo} 30s`, programa, cliente: "Prefeitura Exemplo", duracao: "30", quantidade: 1,
        modoVeiculacao: "datas", datas, diasSemana: [], inicio: datas[0], vencimento: datas.at(-1), naoVence: false,
        pi: "2026-0412", campanha: "Festividades", peca: letra,
      });
    }
  }
  const semanais = [
    { nomeVT: "Mercado Bom Preço — Ofertas 30s", programa: "JMD", cliente: "Mercado Bom Preço", diasSemana: ["seg", "ter", "qua", "qui", "sex"], duracao: "30", quantidade: 1, inicio: somarDias(-20), vencimento: somarDias(25) },
    { nomeVT: "Auto Peças Silva — Institucional 15s", programa: "JMD", cliente: "Auto Peças Silva", diasSemana: ["seg", "qua", "sex"], duracao: "15", quantidade: 2, inicio: somarDias(-60), vencimento: "", naoVence: true },
    { nomeVT: "Agropecuária Vale — Sementes 30s", programa: "CAFO", cliente: "Agropecuária Vale", diasSemana: ["seg", "ter", "qua", "qui", "sex", "sab"], duracao: "30", quantidade: 1, inicio: somarDias(-5), vencimento: somarDias(2) },
  ];
  for (const s of semanais) await api("POST", "/api/opec", { modoVeiculacao: "semana", naoVence: false, ...s });

  // Matérias com datas de entrada diferentes: algumas já foram ao ar, outras
  // ainda não (para a ordem da aba Matérias e do pop-up do Espelho).
  const materias = [
    { titulo: "Colheita da soja começa na região", reporter: "Ana Beatriz", tipo: "VT Completo", duracao: "2:10", status: "Pronto", entrada: somarDias(-9), datasVeiculacao: [{ data: somarDias(-8), local: "SC" }] },
    { titulo: "Feira do produtor no fim de semana", reporter: "Rodrigo Lima", tipo: "NC", duracao: "0:40", status: "Pronto", entrada: somarDias(-6), datasVeiculacao: [] },
    { titulo: "Preço do leite sobe no estado", reporter: "Carla Souza", tipo: "VT", duracao: "1:30", status: "Pronto", entrada: somarDias(-4), datasVeiculacao: [{ data: somarDias(-3), local: "SUCA" }] },
    { titulo: "Vacinação do rebanho contra aftosa", reporter: "Ana Beatriz", tipo: "NV", duracao: "0:50", status: "Edição", entrada: somarDias(-2), datasVeiculacao: [{ data: somarDias(7), local: "CAFO" }] },
    { titulo: "Chuva forte alerta produtores", reporter: "Rodrigo Lima", tipo: "Stand Up", duracao: "1:00", status: "Pronto", entrada: somarDias(-1), datasVeiculacao: [{ data: somarDias(-1), local: "CAFO" }] },
    { titulo: "Cooperativa inaugura armazém", reporter: "Carla Souza", tipo: "VT Completo", duracao: "2:30", status: "Redação", entrada: hojeISO, datasVeiculacao: [] },
  ];
  for (const m of materias) await api("POST", "/api/materias", { cabeca: "", publicacoes: [], sinalizadores: [], ...m });

  // Empresas do topo dos relatórios: quem presta o serviço (Configurações) e
  // quem contratou (Clientes / Fornecedores). Dados fictícios.
  await api("PUT", "/api/config/empresas", { empresas: [
    { id: "emp-tv", nomeFantasia: "TV Exemplo", razaoSocial: "TV Exemplo Comunicação LTDA", cnpj: "12.345.678/0001-90", endereco: "Av. Central, 100 — Centro", telefone: "(64) 3600-0000", email: "comercial@tvexemplo.com.br" },
    { id: "emp-prod", nomeFantasia: "Exemplo Produções", razaoSocial: "Exemplo Produções Audiovisuais ME", cnpj: "98.765.432/0001-10" },
  ] });
  await api("POST", "/api/clientesFornecedores", { tipo: "Cliente", nomeFantasia: "Prefeitura Exemplo", razaoSocial: "Município de Exemplo", cnpj: "11.222.333/0001-44", endereco: "Praça da Matriz, s/n", telefone: "(64) 3600-1111", email: "" });

  const roteiro = [
    { id: "i1", tipo: "custom", retranca: "ABERTURA", duracao: "0:30", texto: "Bom dia! Começa agora o Campo em Foco, com as principais notícias do agronegócio da região." },
    { id: "i2", tipo: "custom", retranca: "COTAÇÕES", duracao: "1:00", texto: "Soja: R$ 128,50 a saca. Milho: R$ 61,20. Boi gordo: R$ 312,00 a arroba." },
    { id: "i3", tipo: "passagem", retranca: "", duracao: "" },
    { id: "i4", tipo: "custom", retranca: "TEMPO", duracao: "0:45", texto: "Previsão de chuva forte à tarde no sudoeste goiano. <<Atenção produtores>> para a janela de plantio." },
    { id: "i5", tipo: "custom", retranca: "ENCERRAMENTO", duracao: "0:20", texto: "Obrigado pela companhia e até amanhã!" },
  ];
  const espelhos = [
    { titulo: "ESPELHO DO PROGRAMA: CAMPO EM FOCO", programaId: "p-cafo", programaNome: "Campo em Foco", programaSigla: "CAFO", programaCor: "#4CAF6D", horarioPrograma: "06:30, 19:00", data: hojeISO, itens: roteiro, criadoPor: "Admin" },
    { titulo: "ESPELHO DO PROGRAMA: JORNAL DO MEIO-DIA", programaId: "p-jmd", programaNome: "Jornal do Meio-Dia", programaSigla: "JMD", programaCor: "#E4372B", horarioPrograma: "12:00", data: hojeISO, itens: roteiro.slice(0, 3), criadoPor: "Admin" },
    { titulo: "ESPELHO DO PROGRAMA: ESPORTE TOTAL", programaId: "p-esp", programaNome: "Esporte Total", programaSigla: "ESPT", programaCor: "", horarioPrograma: "13:00", data: somarDias(-1), itens: roteiro.slice(0, 2), criadoPor: "Admin" },
  ];
  for (const e of espelhos) await api("POST", "/api/espelho", e);
}

// ---------- fotos ----------
const telas = [];
const tela = (nome, fn, depois) => telas.push({ nome, fn, depois });

async function abrirAba(page, rotulo) {
  await page.locator(".nav-item", { hasText: rotulo }).first().click();
  await page.waitForTimeout(500);
}

tela("login", async (page) => {
  await page.context().clearCookies();
  await page.goto(base);
  await page.waitForSelector("text=Entrar no sistema");
});
tela("inicio", async (page) => {
  await page.waitForTimeout(800);
});
tela("opec", async (page) => {
  await abrirAba(page, "OPEC");
});
tela("opec-lancar-pi", async (page) => {
  await abrirAba(page, "OPEC");
  await page.getByRole("button", { name: "Nova inserção" }).click();
  await page.getByRole("button", { name: /Por P\.I\./ }).click();
  const modal = page.locator(".pi-modal");
  await modal.getByLabel("Cliente", { exact: true }).fill("Prefeitura Exemplo");
  await modal.getByPlaceholder("Ex: 202639012").fill("2026-0412");
  await modal.getByPlaceholder("Ex: Dezembro Festividades").fill("Festividades");
  const titulos = ["Natal", "Réveillon", "Fim de ano"];
  for (let i = 0; i < 3; i++) {
    if (i > 0) await modal.getByRole("button", { name: "Adicionar peça" }).click();
    await modal.locator(".pi-peca input").nth(i * 2).fill(titulos[i]);
  }
  // O <Select> do sistema abre uma lista própria (role=listbox).
  for (const rotulo of ["Campo em Foco (CAFO)", "Domingo Rural (DORU)"]) {
    await modal.getByLabel("Adicionar programa").click();
    await page.getByRole("option", { name: rotulo }).click();
  }
  const marcar = async (prog, letra, dias) => {
    await modal.locator(".pi-pincel button", { hasText: new RegExp(`^${letra}$`) }).click();
    for (const d of dias) if (d <= diasMes) await modal.getByLabel(`${prog}, dia ${d}`, { exact: true }).click();
  };
  await marcar("CAFO", "A", [4, 5, 7, 17, 22, 23]);
  await marcar("CAFO", "B", [15, 20, 27, 29, 30]);
  await marcar("CAFO", "C", [9, 11, 24, 25, 28, 31]);
  await marcar("DORU", "A", [6, 13]);
  await modal.locator(".pi-corpo").evaluate((el) => el.scrollTo(0, 230));
});
tela("opec-nova", async (page) => {
  await abrirAba(page, "OPEC");
  await page.getByRole("button", { name: "Nova inserção" }).click();
  await page.waitForSelector(".opec-escolha");
});
tela("opec-datas", async (page) => {
  await abrirAba(page, "OPEC");
  // Qualquer inserção por datas ainda no ar (as vencidas ficam escondidas).
  await page.locator("tr", { hasText: "data(s)" }).first().getByRole("button", { name: "Editar" }).click();
  await page.waitForSelector(".datas-picker");
});
tela("programas-cor", async (page) => {
  await abrirAba(page, "Programas");
  await page.locator("tr", { hasText: "Campo em Foco" }).getByRole("button", { name: "Editar" }).click();
  await page.waitForSelector(".cor-picker");
});
tela("materias", async (page) => {
  await abrirAba(page, "Matérias");
});
// Pop-up "Escolher matérias" do Espelho (CAFO): primeiro as que ainda não
// foram ao ar no CAFO (as de outros programas entram aqui), depois as já
// veiculadas no CAFO, cada grupo da mais recente para a mais antiga.
tela("espelho-materias", async (page) => {
  await abrirAba(page, "Espelho");
  await page.locator(".espelho-linha", { hasText: "CAMPO EM FOCO" }).click();
  await page.getByRole("button", { name: "Escolher matérias" }).click();
  await page.waitForSelector(".espelho-modal-grupo");
});
tela("config-empresas", async (page) => {
  await abrirAba(page, "Configurações");
  await page.getByRole("tab", { name: "Geral" }).click();
  await page.waitForSelector(".empresa-card");
  await page.locator(".backup-section", { hasText: "Empresas nos relatórios" }).scrollIntoViewIfNeeded();
});
// Relatório de OPEC impresso, com o prestador e o contratante no topo.
tela("relatorio-opec", async (page) => {
  await abrirAba(page, "OPEC");
  await page.getByRole("button", { name: "Relatório" }).click();
  const escolher = async (rotulo, opcao) => {
    await page.locator(".relatorio-panel .field", { hasText: rotulo }).locator("button, select").first().click();
    await page.getByRole("option", { name: opcao, exact: true }).click();
  };
  await escolher("Prestador do serviço", "TV Exemplo");
  await escolher("Cliente", "Prefeitura Exemplo");
  await page.waitForSelector(".report-parte >> text=Contratante");
  await page.emulateMedia({ media: "print" });
  await page.setViewportSize({ width: 794, height: 1123 });
  await page.waitForTimeout(300);
}, async (page) => {
  await page.emulateMedia({ media: "screen" });
  await page.setViewportSize({ width: LARGURA, height: ALTURA });
});
tela("espelho", async (page) => {
  await abrirAba(page, "Espelho");
});
tela("espelho-editor", async (page) => {
  await abrirAba(page, "Espelho");
  await page.locator(".espelho-linha", { hasText: "CAMPO EM FOCO" }).click();
  await page.waitForSelector("text=Imprimir");
});

// A folha impressa do espelho (botão "Imprimir"), simulando a impressão.
tela("espelho-impressao", async (page) => {
  await abrirAba(page, "Espelho");
  await page.locator(".espelho-linha", { hasText: "CAMPO EM FOCO" }).click();
  await page.waitForSelector("text=Imprimir");
  await page.emulateMedia({ media: "print" });
  await page.setViewportSize({ width: 794, height: 1123 }); // A4 a 96 dpi
  await page.waitForTimeout(300);
}, async (page) => {
  await page.emulateMedia({ media: "screen" });
  await page.setViewportSize({ width: LARGURA, height: ALTURA });
});

async function main() {
  await esperarServidor();
  console.log("servidor de demonstração no ar:", base);
  await semear();
  console.log("dados de exemplo cadastrados");
  fs.mkdirSync(saida, { recursive: true });
  const navegador = await chromium.launch(opcao("chromium") ? { executablePath: opcao("chromium") } : {});
  const contexto = await navegador.newContext({ viewport: { width: LARGURA, height: ALTURA }, deviceScaleFactor: 1, locale: "pt-BR", timezoneId: "America/Sao_Paulo", colorScheme: temaClaro ? "light" : "dark" });
  const page = await contexto.newPage();
  page.setDefaultTimeout(10000);
  const erros = [];
  page.on("pageerror", (e) => erros.push(e.message));

  const entrar = async () => {
    await contexto.clearCookies();
    await page.goto(base);
    await page.locator("input").first().fill("admin");
    await page.locator("input[type=password]").fill("admin123");
    await page.getByRole("button", { name: "Entrar" }).click();
    await page.waitForSelector(".nav-item");
    await page.evaluate((claro) => {
      localStorage.setItem("sintonia:notif-dismissed", "1");
      if (claro) localStorage.setItem("sintonia:theme", "claro");
      else localStorage.removeItem("sintonia:theme");
    }, temaClaro);
    if (temaClaro) { await page.reload(); await page.waitForSelector(".nav-item"); }
  };

  for (const t of telas) {
    if (so.length && !so.includes(t.nome)) continue;
    if (t.nome === "login") { await t.fn(page); }
    else {
      await entrar();
      await t.fn(page);
    }
    await page.waitForTimeout(400);
    const arquivo = path.join(saida, `${t.nome}.png`);
    await page.screenshot({ path: arquivo });
    if (t.depois) await t.depois(page);
    console.log("ok", path.relative(raiz, arquivo));
  }
  await navegador.close();
  if (erros.length) { console.error("Erros na página:\n" + erros.join("\n")); process.exitCode = 1; }
}

main()
  .catch((e) => { console.error(e); process.exitCode = 1; })
  .finally(() => { encerrar(); process.exit(); });
