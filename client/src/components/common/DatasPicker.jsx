import { useMemo, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { MONTHS, WEEKDAYS, todayISO } from "../../lib/dates.js";
import { diasDoMes, LETRA_DIA } from "../../lib/opec.js";

const mesDe = (iso) => (iso || todayISO()).slice(0, 7);
const somarMes = (anoMes, n) => {
  const [y, m] = anoMes.split("-").map(Number);
  const d = new Date(y, m - 1 + n, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
};

// Calendário para marcar datas avulsas (ex.: as datas de uma peça na P.I.).
// Clique num dia para marcar/desmarcar. Os atalhos marcam um dia da semana
// inteiro do mês visível (ex.: "todas as sextas") — para depois tirar as
// exceções com um clique.
export function DatasPicker({ value = [], onChange }) {
  const marcadas = useMemo(() => new Set(value), [value]);
  const [mes, setMes] = useState(() => mesDe([...value].sort()[0]));
  const dias = useMemo(() => diasDoMes(mes), [mes]);
  const hoje = todayISO();
  const [y, m] = mes.split("-");
  const nomeMes = `${MONTHS.find((mo) => mo.value === m)?.label || m} de ${y}`;

  const alternar = (dia) => {
    const prox = new Set(marcadas);
    if (prox.has(dia)) prox.delete(dia);
    else prox.add(dia);
    onChange([...prox].sort());
  };
  const marcarSemana = (semana) => {
    const doDia = dias.filter((d) => d.semana === semana).map((d) => d.dia);
    const todas = doDia.every((d) => marcadas.has(d));
    const prox = new Set(marcadas);
    doDia.forEach((d) => (todas ? prox.delete(d) : prox.add(d)));
    onChange([...prox].sort());
  };
  const limparMes = () => onChange(value.filter((d) => !d.startsWith(mes)));

  const noMes = value.filter((d) => d.startsWith(mes)).length;
  const vazios = dias[0].semana;

  return (
    <div className="datas-picker">
      <div className="datas-picker-topo">
        <button type="button" className="icon-btn" onClick={() => setMes(somarMes(mes, -1))} aria-label="Mês anterior"><ChevronLeft size={16} /></button>
        <strong>{nomeMes}</strong>
        <button type="button" className="icon-btn" onClick={() => setMes(somarMes(mes, 1))} aria-label="Próximo mês"><ChevronRight size={16} /></button>
      </div>
      <div className="datas-picker-grade">
        {LETRA_DIA.map((l, i) => (
          <span key={i} className={`datas-picker-sem${i === 0 ? " domingo" : ""}`} title={WEEKDAYS[i].full}>{l}</span>
        ))}
        {Array.from({ length: vazios }, (_, i) => <span key={`v${i}`} />)}
        {dias.map((d) => (
          <button
            type="button"
            key={d.dia}
            className={`datas-picker-dia${marcadas.has(d.dia) ? " marcado" : ""}${d.semana === 0 ? " domingo" : ""}${d.dia === hoje ? " hoje" : ""}`}
            onClick={() => alternar(d.dia)}
            aria-pressed={marcadas.has(d.dia)}
            aria-label={`${d.numero} de ${nomeMes}`}
          >
            {d.numero}
          </button>
        ))}
      </div>
      <div className="datas-picker-atalhos">
        <span>Marcar todo(a):</span>
        {WEEKDAYS.map((w, i) => (
          <button type="button" key={w.key} onClick={() => marcarSemana(i)}>{w.label}</button>
        ))}
        {noMes > 0 && <button type="button" onClick={limparMes}>Limpar mês</button>}
      </div>
      <div className="datas-picker-resumo">
        <b>{value.length}</b> data(s) marcada(s){noMes !== value.length ? <> · <b>{noMes}</b> neste mês</> : null}
      </div>
    </div>
  );
}
