import { useEffect, useMemo, useState } from "react";
import { X, Plus, Trash2, FileSpreadsheet, Eraser } from "lucide-react";
import { MONTHS, todayISO } from "../../lib/dates.js";
import { diasDoMes, MODO_DATAS } from "../../lib/opec.js";
import { corDaSigla } from "../../lib/programas.js";
import { clientDisplayName } from "../../lib/financeiro.js";
import { uid } from "../../lib/validators.js";
import { Field } from "../../components/common/Field.jsx";
import { Select } from "../../components/common/Select.jsx";
import { IntegerInput } from "../../components/common/MaskedInputs.jsx";
import { SiglaBadge } from "../../components/common/SiglaBadge.jsx";
import { ClientePicker } from "../../components/pickers/ClientePicker.jsx";

// Cores das peças A, B, C... (mesma ordem sempre, para a grade ficar legível).
const CORES_PECA = ["#4C8BE8", "#E8A93A", "#4CAF6D", "#9B7BEA", "#E05A9C", "#2CB8AC", "#EE7A2F", "#8A919C"];
const LETRAS = "ABCDEFGH";

// Mês padrão da P.I.: o atual; a partir do dia 21, o próximo (P.I. costuma
// chegar no fim do mês anterior).
const proximoMes = () => {
  const d = new Date(todayISO() + "T00:00:00");
  d.setMonth(d.getMonth() + (d.getDate() > 20 ? 1 : 0), 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
};

const pecaVazia = (i) => ({ letra: LETRAS[i], titulo: "", duracao: "30" });

// "Lançar P.I.": copia a grade da P.I. (Pedido de Inserção) do cliente — o
// mês, as peças (A, B, C...) e, para cada programa, em que dia vai cada peça.
// Ao salvar, cria UMA inserção na OPEC para cada peça × programa, no modo
// "datas específicas" — assim a peça "Natal" vai só nos dias marcados, e não
// em toda sexta-feira.
export function LancarPIModal({ open, onClose, onSalvar, programasItems, clientesCadastroItems }) {
  const [cliente, setCliente] = useState("");
  const [numeroPI, setNumeroPI] = useState("");
  const [campanha, setCampanha] = useState("");
  const [mes, setMes] = useState(proximoMes);
  const [pecas, setPecas] = useState([pecaVazia(0)]);
  const [linhas, setLinhas] = useState([]); // [{ programa, dias: { "AAAA-MM-DD": "A" } }]
  const [pincel, setPincel] = useState("A");
  const [salvando, setSalvando] = useState(false);
  const [erro, setErro] = useState("");

  useEffect(() => {
    if (!open) return;
    setCliente(""); setNumeroPI(""); setCampanha(""); setMes(proximoMes());
    setPecas([pecaVazia(0)]); setLinhas([]); setPincel("A"); setErro(""); setSalvando(false);
  }, [open]);

  const dias = useMemo(() => diasDoMes(mes), [mes]);
  const [ano, mm] = mes.split("-");
  const anos = useMemo(() => {
    const a = Number(todayISO().slice(0, 4));
    return [a - 1, a, a + 1, a + 2].map(String);
  }, []);

  const corPeca = (letra) => CORES_PECA[Math.max(0, LETRAS.indexOf(letra))];
  const programasLivres = (programasItems || []).filter((p) => !linhas.some((l) => l.programa === (p.sigla || p.nome)));

  const trocarMes = (novo) => {
    setMes(novo);
    // As marcações são do mês: trocar o mês limpa a grade (mantém as linhas).
    setLinhas((ls) => ls.map((l) => ({ ...l, dias: {} })));
  };

  const atualizarPeca = (i, campo, valor) => setPecas((ps) => ps.map((p, k) => (k === i ? { ...p, [campo]: valor } : p)));
  const adicionarPeca = () => setPecas((ps) => (ps.length >= LETRAS.length ? ps : [...ps, pecaVazia(ps.length)]));
  const removerPeca = (i) => {
    const letra = pecas[i].letra;
    // Reetiqueta as seguintes (A, B, C sem buracos) e ajusta a grade junto.
    const restantes = pecas.filter((_, k) => k !== i);
    const mapa = {};
    restantes.forEach((p, k) => { mapa[p.letra] = LETRAS[k]; });
    setPecas(restantes.map((p, k) => ({ ...p, letra: LETRAS[k] })));
    setLinhas((ls) => ls.map((l) => ({
      ...l,
      dias: Object.fromEntries(Object.entries(l.dias).filter(([, v]) => v !== letra).map(([d, v]) => [d, mapa[v]])),
    })));
    if (pincel === letra || !mapa[pincel]) setPincel("A");
    else setPincel(mapa[pincel]);
  };

  const adicionarLinha = (programa) => { if (programa) setLinhas((ls) => [...ls, { programa, dias: {} }]); };
  const removerLinha = (i) => setLinhas((ls) => ls.filter((_, k) => k !== i));

  // Clique na célula: pinta com a peça do pincel; clicar de novo com a mesma
  // peça apaga. Com a borracha (pincel ""), sempre apaga.
  const clicarCelula = (i, dia) => {
    setLinhas((ls) => ls.map((l, k) => {
      if (k !== i) return l;
      const prox = { ...l.dias };
      if (!pincel || prox[dia] === pincel) delete prox[dia];
      else prox[dia] = pincel;
      return { ...l, dias: prox };
    }));
  };

  const totalLinha = (l) => Object.keys(l.dias).length;
  const totalDia = (dia) => linhas.reduce((s, l) => s + (l.dias[dia] ? 1 : 0), 0);
  const totalGeral = linhas.reduce((s, l) => s + totalLinha(l), 0);

  // O que vai ser criado na OPEC: uma inserção por peça × programa.
  const insercoes = useMemo(() => {
    const out = [];
    for (const l of linhas) {
      for (const p of pecas) {
        const datas = Object.entries(l.dias).filter(([, v]) => v === p.letra).map(([d]) => d).sort();
        if (datas.length === 0) continue;
        const titulo = p.titulo.trim() || `Peça ${p.letra}`;
        out.push({
          id: uid(),
          nomeVT: `${cliente.trim()} — ${titulo} ${p.duracao || 30}s`,
          programa: l.programa,
          cliente: cliente.trim(),
          duracao: String(p.duracao || "30"),
          quantidade: 1,
          modoVeiculacao: MODO_DATAS,
          datas,
          diasSemana: [],
          inicio: datas[0],
          vencimento: datas[datas.length - 1],
          naoVence: false,
          pi: numeroPI.trim(),
          campanha: campanha.trim(),
          peca: p.letra,
        });
      }
    }
    return out;
  }, [linhas, pecas, cliente, numeroPI, campanha]);

  const salvar = async () => {
    if (!cliente.trim()) return setErro("Informe o cliente.");
    if (insercoes.length === 0) return setErro("Marque pelo menos um dia na grade.");
    setErro("");
    setSalvando(true);
    try {
      await onSalvar(insercoes);
      onClose();
    } catch (e) {
      setErro(e?.message || "Não foi possível salvar. Tente de novo.");
    } finally {
      setSalvando(false);
    }
  };

  if (!open) return null;

  return (
    <div className="confirm-overlay" onClick={onClose}>
      <div className="espelho-modal pi-modal" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Lançar P.I.">
        <div className="espelho-modal-header">
          <h3><FileSpreadsheet size={17} style={{ verticalAlign: "-3px", marginRight: 6 }} />Lançar P.I. (pedido de inserção)</h3>
          <button className="icon-btn" onClick={onClose} aria-label="Fechar"><X size={18} /></button>
        </div>

        <div className="pi-corpo">
          <div className="pi-cabecalho">
            <div className="field">
              <span className="field-label">Cliente</span>
              <input value={cliente} onChange={(e) => setCliente(e.target.value)} placeholder="Ex: Prefeitura de Jataí" aria-label="Cliente" />
              <ClientePicker clientesCadastro={clientesCadastroItems} onSelect={(c) => setCliente(clientDisplayName(c))} />
            </div>
            <Field label="Nº da P.I.">
              <input className="mono" value={numeroPI} onChange={(e) => setNumeroPI(e.target.value)} placeholder="Ex: 202639012" />
            </Field>
            <Field label="Campanha">
              <input value={campanha} onChange={(e) => setCampanha(e.target.value)} placeholder="Ex: Dezembro Festividades" />
            </Field>
            <Field label="Mês de veiculação">
              <div style={{ display: "flex", gap: 6 }}>
                <Select value={mm} onChange={(e) => trocarMes(`${ano}-${e.target.value}`)}>
                  {MONTHS.map((m) => <option key={m.value} value={m.value}>{m.label}</option>)}
                </Select>
                <Select value={ano} onChange={(e) => trocarMes(`${e.target.value}-${mm}`)}>
                  {anos.map((a) => <option key={a} value={a}>{a}</option>)}
                </Select>
              </div>
            </Field>
          </div>

          <section>
            <h4 className="pi-secao-titulo">Peças (materiais)</h4>
            <div className="pi-pecas">
              {pecas.map((p, i) => (
                <div className="pi-peca" key={p.letra}>
                  <span className="pi-peca-letra" style={{ "--peca": corPeca(p.letra) }}>{p.letra}</span>
                  <input value={p.titulo} onChange={(e) => atualizarPeca(i, "titulo", e.target.value)} placeholder={`Título do comercial ${p.letra} (ex: Natal)`} />
                  <IntegerInput className="mono" max={5} value={p.duracao} onChange={(v) => atualizarPeca(i, "duracao", v)} placeholder="30" aria-label={`Duração da peça ${p.letra} em segundos`} />
                  <button type="button" className="icon-btn danger" onClick={() => removerPeca(i)} disabled={pecas.length === 1} aria-label={`Remover peça ${p.letra}`}><Trash2 size={15} /></button>
                </div>
              ))}
            </div>
            {pecas.length < LETRAS.length && (
              <button type="button" className="btn-ghost" style={{ marginTop: 8 }} onClick={adicionarPeca}><Plus size={15} /> Adicionar peça</button>
            )}
          </section>

          <section>
            <h4 className="pi-secao-titulo">Grade do mês</h4>
            <div className="pi-pincel">
              <span>Clique nos dias para marcar a peça:</span>
              {pecas.map((p) => (
                <button type="button" key={p.letra} className={pincel === p.letra ? "ativo" : ""} style={{ "--peca": corPeca(p.letra) }} onClick={() => setPincel(p.letra)} title={p.titulo || `Peça ${p.letra}`}>{p.letra}</button>
              ))}
              <button type="button" className={`borracha${pincel === "" ? " ativo" : ""}`} onClick={() => setPincel("")}><Eraser size={13} style={{ verticalAlign: "-2px" }} /> Apagar</button>
            </div>
            <div className="pi-grade-wrap" style={{ marginTop: 8 }}>
              <table className="pi-grade">
                <thead>
                  <tr>
                    <th className="pi-prog">Programa</th>
                    {dias.map((d) => <th key={d.dia} className={d.semana === 0 ? "domingo" : ""}>{String(d.numero).padStart(2, "0")}</th>)}
                    <th className="pi-total">Total</th>
                  </tr>
                  <tr>
                    <th className="pi-prog" />
                    {dias.map((d) => <th key={d.dia} className={d.semana === 0 ? "domingo" : ""}>{d.letra}</th>)}
                    <th className="pi-total" />
                  </tr>
                </thead>
                <tbody>
                  {linhas.map((l, i) => (
                    <tr key={l.programa}>
                      <td className="pi-prog">
                        <SiglaBadge sigla={l.programa} cor={corDaSigla(programasItems, l.programa)} />
                        {(programasItems || []).find((p) => (p.sigla || p.nome) === l.programa)?.nome || ""}
                        <button type="button" className="icon-btn danger pi-prog-remover" onClick={() => removerLinha(i)} aria-label={`Remover ${l.programa}`}><Trash2 size={13} /></button>
                      </td>
                      {dias.map((d) => {
                        const v = l.dias[d.dia];
                        return (
                          <td key={d.dia}>
                            <button
                              type="button"
                              className={`pi-celula${v ? " marcada" : ""}${d.semana === 0 ? " domingo" : ""}`}
                              style={v ? { "--peca": corPeca(v) } : undefined}
                              onClick={() => clicarCelula(i, d.dia)}
                              aria-label={`${l.programa}, dia ${d.numero}${v ? `: peça ${v}` : ""}`}
                            >
                              {v || ""}
                            </button>
                          </td>
                        );
                      })}
                      <td className="pi-total">{totalLinha(l)}</td>
                    </tr>
                  ))}
                  <tr>
                    <td className="pi-prog">
                      <Select value="" onChange={(e) => adicionarLinha(e.target.value)} aria-label="Adicionar programa">
                        <option value="">+ Adicionar programa…</option>
                        {programasLivres.map((p) => (
                          <option key={p.id} value={p.sigla || p.nome}>{p.nome}{p.sigla ? ` (${p.sigla})` : ""}</option>
                        ))}
                      </Select>
                    </td>
                    <td colSpan={dias.length + 1} />
                  </tr>
                </tbody>
                <tfoot>
                  <tr>
                    <td className="pi-prog">Total de inserções diárias</td>
                    {dias.map((d) => <td key={d.dia}>{totalDia(d.dia) || ""}</td>)}
                    <td className="pi-total">{totalGeral}</td>
                  </tr>
                </tfoot>
              </table>
            </div>
          </section>

          <section>
            <h4 className="pi-secao-titulo">Vai ser criado na OPEC</h4>
            {insercoes.length === 0 ? (
              <p className="field-hint">Adicione um programa e marque os dias de cada peça.</p>
            ) : (
              <ul className="pi-previa-lista">
                {insercoes.map((ins) => (
                  <li key={ins.id}>
                    <b>{ins.peca}</b> · {ins.nomeVT} — <b>{ins.programa}</b>, {ins.datas.length} inserção(ões): dias {ins.datas.map((d) => d.slice(8)).join(", ")}
                  </li>
                ))}
              </ul>
            )}
            <div className="pi-resumo" style={{ marginTop: 8 }}>
              <span>Total de inserções: <b>{totalGeral}</b></span>
              <span>Lançamentos na OPEC: <b>{insercoes.length}</b></span>
            </div>
          </section>
        </div>

        <div className="espelho-modal-footer">
          <span className="espelho-modal-count">{erro ? <span style={{ color: "var(--red)" }}>{erro}</span> : "Cada peça × programa vira uma inserção com as datas exatas da P.I."}</span>
          <button className="btn-ghost" onClick={onClose}>Cancelar</button>
          <button className="btn-primary" onClick={salvar} disabled={salvando}>{salvando ? "Salvando..." : `Lançar ${totalGeral} inserção(ões)`}</button>
        </div>
      </div>
    </div>
  );
}
