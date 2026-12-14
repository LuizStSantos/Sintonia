// Confere que o painel só chama rotas que existem no servidor (src/api/mod.rs).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const raiz = fileURLToPath(new URL("../..", import.meta.url));
const rotas = readFileSync(`${raiz}src/api/mod.rs`, "utf8");
const js = readFileSync(`${raiz}web/app.js`, "utf8");
const existentes = [...rotas.matchAll(/\.route\(\s*"([^"]+)"/g)].map((m) => m[1]);
const normalizar = (r) => r.replace(/\$\{[^}]+\}/g, ":p").replace(/\{[^}]+\}/g, ":p").split("?")[0];
const prefixos = { "/active-targets": "/api/encoder" };
const conhecidas = new Set(
  existentes.map((r) => normalizar(r.startsWith("/health") || r.startsWith("/oauth") ? r : `${prefixos[r] ?? "/api"}${r}`)),
);
const chamadas = [...js.matchAll(/api\("(?:GET|POST|PUT|PATCH|DELETE)",\s*[`"]([^`"]+)[`"]/g)].map((m) => normalizar(m[1]));
// Segmento a segmento; ":p" (parâmetro) casa com qualquer coisa dos dois lados.
const casa = (a, b) => {
  const x = a.split("/");
  const y = b.split("/");
  return x.length === y.length && x.every((s, i) => s === y[i] || s === ":p" || y[i] === ":p");
};
const faltando = chamadas.filter((c) => ![...conhecidas].some((k) => casa(k, c)));
if (faltando.length) {
  console.error("O painel chama rotas que não existem:\n" + faltando.join("\n"));
  process.exit(1);
}
console.log(`painel ok: ${chamadas.length} chamadas, todas para rotas existentes.`);
