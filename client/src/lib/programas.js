const getHorarios = (item) => {
  if (Array.isArray(item?.horarios) && item.horarios.length > 0) return item.horarios;
  if (item?.horario) return [item.horario];
  return [];
};
const formatHorarios = (item) => {
  const h = getHorarios(item);
  return h.length > 0 ? h.join(", ") : "—";
};

// Conta quantas vezes um break realmente vai ao ar entre duas datas, com
// base nos dias da semana marcados (ex: seg/qua/sex). Usado no relatório —
// já que OPEC não tem "vencimento" fixo por mês, mas sim uma
// recorrência semanal que pode ou não ter data de fim.

// Cor do programa (a da sigla, usada no selo do Espelho e no Sintonia
// Teleprompter). Fica no cadastro do programa como "#RRGGBB" (campo `cor`).
// Sem cor escolhida, vale a cor automática de sempre (calculada pela sigla —
// ver tomDoPrograma em lib/espelho.js), então nada muda para quem não mexer.
//
// CONTRATO COM O SINTONIA TELEPROMPTER: a API devolve essa cor em cada
// espelho como `programaCor` ("#RRGGBB" ou ""). O teleprompter desenha o selo
// com a mesma conta do .badge-cor do CSS (fundo 16%, borda 40%, texto 85%).
// Mudou o formato? Abra o PR no teleprompter (ver CLAUDE.md).
const CORES_PROGRAMA = [
  { nome: "Azul", hex: "#4C8BE8" },
  { nome: "Verde", hex: "#4CAF6D" },
  { nome: "Âmbar", hex: "#E8A93A" },
  { nome: "Vermelho", hex: "#E4372B" },
  { nome: "Roxo", hex: "#9B7BEA" },
  { nome: "Turquesa", hex: "#2CB8AC" },
  { nome: "Rosa", hex: "#E05A9C" },
  { nome: "Laranja", hex: "#EE7A2F" },
  { nome: "Lima", hex: "#9BC53D" },
  { nome: "Cinza", hex: "#8A919C" },
];

const corValida = (c) => (typeof c === "string" && /^#[0-9a-fA-F]{6}$/.test(c.trim()) ? c.trim().toUpperCase() : "");

// Cor do programa de uma sigla (ou nome), procurando no cadastro.
const corDaSigla = (programas, sigla) => {
  const s = String(sigla || "").trim().toLowerCase();
  if (!s) return "";
  const p = (programas || []).find((pp) => (pp.sigla || pp.nome || "").trim().toLowerCase() === s);
  return corValida(p?.cor);
};

// Cor do programa de um espelho: a do cadastro (pelo id, depois pela sigla);
// se o programa não existe mais, a que ficou gravada no espelho.
const corDoEspelho = (programas, esp) => {
  const lista = programas || [];
  const sigla = String(esp?.programaSigla || esp?.programaNome || "").trim().toLowerCase();
  const p = lista.find((pp) => esp?.programaId && pp.id === esp.programaId)
    || lista.find((pp) => sigla && (pp.sigla || pp.nome || "").trim().toLowerCase() === sigla);
  return p ? corValida(p.cor) : corValida(esp?.programaCor);
};

export { getHorarios, formatHorarios, CORES_PROGRAMA, corValida, corDaSigla, corDoEspelho };
