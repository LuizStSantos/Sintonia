import { useEffect, useState } from "react";
import { Building2, Check, AlertTriangle, Pencil, Trash2, Plus } from "lucide-react";
import { apiGetEmpresas, apiSetEmpresas } from "../../api/configuracoes.js";
import { Field } from "../../components/common/Field.jsx";
import { ValidatedInput } from "../../components/common/ValidatedInput.jsx";
import { ConfirmDialog } from "../../components/common/ConfirmDialog.jsx";

const VAZIA = { nomeFantasia: "", razaoSocial: "", cnpj: "", endereco: "", telefone: "", email: "" };
export const nomeDaEmpresa = (e) => e?.nomeFantasia || e?.razaoSocial || "";

// Cadastro das empresas que prestam o serviço (a emissora, uma produtora...).
// No relatório a pessoa escolhe qual delas sai no topo do PDF, ou nenhuma.
export function EmpresasSecao() {
  const [lista, setLista] = useState(null);
  const [erro, setErro] = useState("");
  const [form, setForm] = useState(null); // empresa em edição (nova ou existente)
  const [msg, setMsg] = useState(null);
  const [remover, setRemover] = useState(null);
  useEffect(() => { apiGetEmpresas().then((c) => setLista(c.empresas)).catch((e) => setErro(e.message)); }, []);

  const gravar = async (nova, texto) => {
    setMsg(null);
    try { const r = await apiSetEmpresas(nova); setLista(r.empresas); setMsg({ ok: true, t: texto }); return true; }
    catch (e) { setMsg({ ok: false, t: e.message }); return false; }
  };
  const salvar = async () => {
    const nome = nomeDaEmpresa(form).trim();
    const nova = form.id ? lista.map((e) => (e.id === form.id ? form : e)) : [...lista, form];
    if (await gravar(nova, `${nome || "Empresa"} salva.`)) setForm(null);
  };

  if (erro) return <div className="backup-section"><p className="duplicate-warning">{erro}</p></div>;
  if (!lista) return <div className="backup-section"><p>Carregando...</p></div>;
  const campo = (k) => ({ value: form[k] || "", onChange: (e) => setForm({ ...form, [k]: e.target.value }) });
  return (
    <div className="backup-section">
      <h3><Building2 size={16} /> Empresas nos relatórios</h3>
      <p>Empresas que prestam o serviço (a emissora, a produtora...). Ao gerar um relatório, escolha qual delas sai no topo do PDF — ou nenhuma. A empresa contratante vem do cadastro em Clientes / Fornecedores.</p>
      {lista.length === 0 && !form && <p className="empresas-vazio">Nenhuma empresa cadastrada.</p>}
      <div className="empresas-lista">
        {lista.map((e) => (
          <div key={e.id} className="empresa-card">
            <div className="empresa-card-texto">
              <strong>{nomeDaEmpresa(e)}</strong>
              {e.razaoSocial && e.razaoSocial !== nomeDaEmpresa(e) && <span>{e.razaoSocial}</span>}
              {e.cnpj && <span className="mono">CNPJ {e.cnpj}</span>}
            </div>
            <button type="button" className="icon-btn" onClick={() => { setMsg(null); setForm({ ...VAZIA, ...e }); }} aria-label={`Editar ${nomeDaEmpresa(e)}`}><Pencil size={15} /></button>
            <button type="button" className="icon-btn" onClick={() => setRemover(e)} aria-label={`Remover ${nomeDaEmpresa(e)}`}><Trash2 size={15} /></button>
          </div>
        ))}
      </div>
      {form ? (
        <div className="empresa-form">
          <Field label="Nome fantasia"><input {...campo("nomeFantasia")} placeholder="Ex.: Sucesso no Campo" maxLength={160} /></Field>
          <Field label="Razão social"><input {...campo("razaoSocial")} placeholder="Razão social completa" maxLength={160} /></Field>
          <Field label="CNPJ"><ValidatedInput type="cnpj" className="mono" value={form.cnpj || ""} onChange={(v) => setForm({ ...form, cnpj: v })} placeholder="00.000.000/0000-00" /></Field>
          <Field label="Endereço (opcional)"><input {...campo("endereco")} maxLength={160} /></Field>
          <Field label="Telefone (opcional)"><ValidatedInput type="phone" value={form.telefone || ""} onChange={(v) => setForm({ ...form, telefone: v })} placeholder="(00) 00000-0000" /></Field>
          <Field label="E-mail (opcional)"><input {...campo("email")} maxLength={160} /></Field>
          <div className="empresa-form-acoes">
            <button type="button" className="btn-ghost" onClick={() => setForm(null)}>Cancelar</button>
            <button type="button" className="btn-primary" onClick={salvar} disabled={!nomeDaEmpresa(form).trim()}>Salvar empresa</button>
          </div>
        </div>
      ) : (
        <button type="button" className="btn-primary" onClick={() => { setMsg(null); setForm({ ...VAZIA }); }}><Plus size={15} /> Adicionar empresa</button>
      )}
      {msg && (
        <p className={msg.ok ? "picker-confirm" : "duplicate-warning"} style={{ marginTop: 10 }}>
          {msg.ok ? <Check size={13} /> : <AlertTriangle size={15} />} <span>{msg.t}</span>
        </p>
      )}
      <ConfirmDialog
        open={!!remover}
        title="Remover empresa"
        message={remover ? `Remover ${nomeDaEmpresa(remover)} da lista? Ela deixa de aparecer para escolher nos relatórios.` : ""}
        confirmLabel="Remover"
        onCancel={() => setRemover(null)}
        onConfirm={async () => { const e = remover; setRemover(null); await gravar(lista.filter((x) => x.id !== e.id), `${nomeDaEmpresa(e)} removida.`); }}
      />
    </div>
  );
}
