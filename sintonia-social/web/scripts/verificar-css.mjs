// Regra do ecossistema Sintonia: cores SÓ por variável CSS (tema claro e
// escuro). Valores de cor só podem aparecer dentro dos blocos :root.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const raiz = fileURLToPath(new URL("..", import.meta.url));
const css = readFileSync(`${raiz}app.css`, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const COR = /#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(/;
const erros = [];
let profundidade = 0;
let emRoot = false;
css.split("\n").forEach((linha, i) => {
  if (profundidade === 0 && /^\s*:root(\[data-theme="claro"\])?\s*\{/.test(linha)) emRoot = true;
  if (!emRoot && COR.test(linha) && !linha.includes("@import")) erros.push(`app.css:${i + 1}: ${linha.trim()}`);
  for (const c of linha) {
    if (c === "{") profundidade++;
    if (c === "}") profundidade--;
  }
  if (profundidade === 0) emRoot = false;
});
// Os dois temas precisam declarar as mesmas variáveis.
const vars = (bloco) => new Set([...bloco.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
const escuro = css.match(/:root\{([\s\S]*?)\}/)?.[1] ?? "";
const claro = css.match(/:root\[data-theme="claro"\]\{([\s\S]*?)\}/)?.[1] ?? "";
for (const v of vars(escuro)) {
  if (!vars(claro).has(v) && v !== "--on-accent") erros.push(`variável ${v} sem valor no tema claro`);
}
if (erros.length) {
  console.error("Cores fora das variáveis CSS:\n" + erros.join("\n"));
  process.exit(1);
}
console.log("app.css ok: cores só por variáveis, tema claro completo.");
