import { tomDoPrograma } from "../../lib/espelho.js";
import { corValida } from "../../lib/programas.js";

// Selo com a sigla do programa. Com a cor escolhida na aba Programas, usa
// ela; sem cor, a cor automática de sempre (pela sigla). O Sintonia
// Teleprompter desenha o mesmo selo — ver o contrato em lib/programas.js.
export function SiglaBadge({ sigla, cor, className = "", title }) {
  if (!sigla) return null;
  const c = corValida(cor);
  if (c) {
    return (
      <span className={`badge badge-cor ${className}`} style={{ "--selo": c }} title={title}>
        {sigla}
      </span>
    );
  }
  return <span className={`badge badge-${tomDoPrograma(sigla)} ${className}`} title={title}>{sigla}</span>;
}
