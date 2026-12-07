// Cor da sigla do programa nos espelhos (contrato com o Sintonia Teleprompter).
//
// O cadastro do programa guarda `cor` ("#RRGGBB", ou vazio = automática).
// Quem lê GET /api/espelho recebe em cada espelho `programaCor` com a cor
// ATUAL do programa — assim mudar a cor na aba Programas muda também os
// espelhos já salvos, no site e no teleprompter. Se o programa foi apagado,
// fica a cor que estava gravada no espelho.
//
// Mudou o nome do campo ou o formato? Abra o PR no Sintonia Teleprompter
// (ver CLAUDE.md, "Contrato com o Sintonia Teleprompter").
import { listItems } from "./db.js";

const HEX = /^#[0-9a-fA-F]{6}$/;
export const corValida = (c) => (typeof c === "string" && HEX.test(c.trim()) ? c.trim().toUpperCase() : "");

export function comCorDoPrograma(espelhos, programas = listItems("programas")) {
  const porId = new Map();
  const porSigla = new Map();
  for (const p of programas) {
    if (p.id) porId.set(p.id, p);
    const s = String(p.sigla || p.nome || "").trim().toLowerCase();
    if (s && !porSigla.has(s)) porSigla.set(s, p);
  }
  return espelhos.map((e) => {
    const sigla = String(e.programaSigla || e.programaNome || "").trim().toLowerCase();
    const p = (e.programaId && porId.get(e.programaId)) || porSigla.get(sigla);
    return { ...e, programaCor: p ? corValida(p.cor) : corValida(e.programaCor) };
  });
}
