import { WEEKDAY_KEYS_BY_INDEX, WEEKDAYS, formatWeekdays, formatDateBR, addDaysISO } from "./dates.js";

// Uma inserção da OPEC tem dois jeitos de dizer quando vai ao ar:
//
//  - "semana" (o jeito antigo, padrão): dias da semana fixos (`diasSemana`),
//    entre o início e o vencimento. Ex.: todo seg/qua/sex até 30/09.
//  - "datas": uma lista de datas exatas (`datas`, AAAA-MM-DD), como vem na
//    P.I. do cliente. Ex.: peça "Natal" nos dias 04, 05, 07, 17, 22 e 23 —
//    e NÃO nas outras sextas. Nesse modo o início e o vencimento são a
//    primeira e a última data da lista (o resto do sistema — "vencem em
//    breve", relatórios, limpeza de vencidos — continua funcionando igual).
//
// Itens antigos não têm `modoVeiculacao`: são "semana".
export const MODO_SEMANA = "semana";
export const MODO_DATAS = "datas";

export const modoDoItem = (i) => (i?.modoVeiculacao === MODO_DATAS ? MODO_DATAS : MODO_SEMANA);

export const datasDoItem = (i) =>
  modoDoItem(i) === MODO_DATAS ? [...new Set((i.datas || []).filter((d) => /^\d{4}-\d{2}-\d{2}$/.test(d)))].sort() : [];

const chaveDoDia = (dia) => WEEKDAY_KEYS_BY_INDEX[new Date(dia + "T00:00:00").getDay()];

// O VT vai ao ar nesse dia (AAAA-MM-DD)? É a ÚNICA regra usada pela aba OPEC,
// pelo Espelho (tempo das passagens de bloco), pelo painel de Início e pelos
// Relatórios — não repita essa conta em outro lugar.
export const noArNoDia = (i, dia) => {
  if (modoDoItem(i) === MODO_DATAS) return datasDoItem(i).includes(dia);
  if (!(i.diasSemana || []).includes(chaveDoDia(dia))) return false;
  if (i.inicio && i.inicio > dia) return false;
  if (!i.naoVence && i.vencimento && i.vencimento < dia) return false;
  return true;
};

// Quantas vezes o VT vai ao ar entre `de` e `ate` (inclusive), já contando a
// quantidade por break.
export const insercoesNoPeriodo = (i, de, ate) => {
  if (!de || !ate || de > ate) return 0;
  const qtd = Number(i.quantidade) || 1;
  if (modoDoItem(i) === MODO_DATAS) return datasDoItem(i).filter((d) => d >= de && d <= ate).length * qtd;
  let n = 0;
  for (let d = de, guarda = 0; d <= ate && guarda < 4000; d = addDaysISO(d, 1), guarda++) {
    if (noArNoDia(i, d)) n++;
  }
  return n * qtd;
};

// Chaves dos dias da semana em que o VT aparece (no modo "datas", os dias da
// semana das datas escolhidas) — para o filtro "Todos os dias" da aba.
export const diasSemanaDoItem = (i) => {
  if (modoDoItem(i) !== MODO_DATAS) return i.diasSemana || [];
  return [...new Set(datasDoItem(i).map(chaveDoDia))];
};

// Texto curto para a coluna "Quando vai ao ar".
export const descreverVeiculacao = (i) => {
  if (modoDoItem(i) !== MODO_DATAS) return formatWeekdays(i.diasSemana);
  const datas = datasDoItem(i);
  if (datas.length === 0) return "—";
  const meses = new Set(datas.map((d) => d.slice(0, 7)));
  if (meses.size === 1) {
    const [y, m] = datas[0].split("-");
    return `${datas.length} data(s): ${datas.map((d) => d.slice(8)).join(", ")}/${m}/${y}`;
  }
  return `${datas.length} data(s): ${datas.map((d) => formatDateBR(d).slice(0, 5)).join(", ")}`;
};

// Converte o formulário antes de salvar: no modo "datas", início/vencimento
// acompanham as datas e os dias da semana ficam vazios.
export const normalizarInsercao = (form) => {
  if (modoDoItem(form) !== MODO_DATAS) {
    const { datas, ...resto } = form;
    return { ...resto, modoVeiculacao: MODO_SEMANA };
  }
  const datas = datasDoItem(form);
  return {
    ...form,
    modoVeiculacao: MODO_DATAS,
    datas,
    diasSemana: [],
    inicio: datas[0] || "",
    vencimento: datas[datas.length - 1] || "",
    naoVence: false,
  };
};

// Abreviação do dia da semana como na P.I. (D S T Q Q S S).
export const LETRA_DIA = ["D", "S", "T", "Q", "Q", "S", "S"];

// Dias de um mês (AAAA-MM) com o dia da semana, para as grades.
export const diasDoMes = (anoMes) => {
  const [y, m] = anoMes.split("-").map(Number);
  const total = new Date(y, m, 0).getDate();
  return Array.from({ length: total }, (_, k) => {
    const dia = `${anoMes}-${String(k + 1).padStart(2, "0")}`;
    const semana = new Date(y, m - 1, k + 1).getDay();
    return { dia, numero: k + 1, semana, letra: LETRA_DIA[semana], chave: WEEKDAYS[semana].key };
  });
};
