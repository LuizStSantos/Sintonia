import { CORES_PROGRAMA, corValida } from "../../lib/programas.js";
import { SiglaBadge } from "../common/SiglaBadge.jsx";

// Escolha da cor da sigla do programa: "Automática" (a cor de sempre,
// calculada pela sigla), uma das cores prontas ou qualquer outra.
export function CorProgramaPicker({ value, onChange, sigla }) {
  const atual = corValida(value);
  const pronta = CORES_PROGRAMA.some((c) => c.hex === atual);
  return (
    <div>
      <div className="cor-picker" role="radiogroup" aria-label="Cor do programa">
        <button type="button" role="radio" aria-checked={!atual} className={`cor-chip cor-chip-auto${!atual ? " ativa" : ""}`} onClick={() => onChange("")}>
          Automática
        </button>
        {CORES_PROGRAMA.map((c) => (
          <button
            type="button"
            role="radio"
            aria-checked={atual === c.hex}
            key={c.hex}
            className={`cor-chip${atual === c.hex ? " ativa" : ""}`}
            style={{ "--chip": c.hex }}
            onClick={() => onChange(c.hex)}
            title={c.nome}
            aria-label={c.nome}
          />
        ))}
        <label className="cor-custom" title="Escolher outra cor">
          <input type="color" value={atual || "#4C8BE8"} onChange={(e) => onChange(e.target.value.toUpperCase())} aria-label="Outra cor" />
          {atual && !pronta ? <span className="mono">{atual}</span> : "Outra"}
        </label>
      </div>
      <div className="cor-previa">
        <span>Como fica no Espelho e no Teleprompter:</span>
        <SiglaBadge sigla={sigla || "SIGLA"} cor={atual} />
      </div>
    </div>
  );
}
