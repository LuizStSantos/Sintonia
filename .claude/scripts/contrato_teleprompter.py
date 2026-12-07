#!/usr/bin/env python3
"""Diz se uma mudança mexe no contrato com o Sintonia Teleprompter.

Uso (na raiz do repositório):
    python3 .claude/scripts/contrato_teleprompter.py              # branch atual x main
    python3 .claude/scripts/contrato_teleprompter.py --base origin/main
    python3 .claude/scripts/contrato_teleprompter.py --files server/index.js
    python3 .claude/scripts/contrato_teleprompter.py --hook       # hook do Claude Code (lê JSON da entrada)

Sai com código 0 sempre (é aviso, não bloqueio). Quando há impacto, imprime
o que o teleprompter usa daquele arquivo e o próximo passo: abrir o PR no
repositório LuizStSantos/Sintonia-Teleprompter (ver docs/CONTRATO-TELEPROMPTER.md).
Sem dependências externas, sem rede.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]

# arquivo -> o que o teleprompter depende dele
CONTRATO = {
    "server/index.js": "rotas /api/auth/login, /api/auth/me, /api/auth/logout, GET/PUT /api/espelho",
    "server/auth.js": "cookie de sessão (COOKIE_NAME) e validade do login",
    "server/db.js": "formato do registro do espelho (criadoEm, itens) e da coleção programas",
    "server/espelhoVistos.js": "aplicarAlteracao: o que o PUT /api/espelho grava",
    "server/programaCor.js": "campo programaCor devolvido em GET /api/espelho",
    "server/loginGuard.js": "bloqueio de login (mensagens que o teleprompter mostra)",
    "client/src/lib/espelho.js": "tomDoPrograma (cor automática da sigla) e tipos de item",
    "client/src/lib/programas.js": "cores dos programas (CORES_PROGRAMA, corValida)",
    "client/src/components/common/SiglaBadge.jsx": "desenho do selo da sigla",
    "client/src/features/espelho/EspelhoTab.jsx": "campos gravados no espelho e o TXT (// laudas, << >> destaque)",
    "docs/CONTRATO-TELEPROMPTER.md": "o próprio contrato",
}
# Trechos do CSS que o teleprompter copia (cores dos selos).
CSS = "client/src/styles/index.css"
CSS_TRECHOS = (".badge-blue", ".badge-green", ".badge-amber", ".badge-purple", ".badge-teal", ".badge-cor", "--panel", "--text:")


def alterados(base: str) -> list[str]:
    def git(*args: str) -> list[str]:
        r = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
        return [l for l in r.stdout.splitlines() if l.strip()] if r.returncode == 0 else []

    arquivos = set(git("diff", "--name-only", f"{base}...HEAD"))
    arquivos |= set(git("diff", "--name-only", "HEAD"))
    arquivos |= set(git("ls-files", "--others", "--exclude-standard"))
    return sorted(arquivos)


def css_mexeu(base: str | None) -> bool:
    args = ["git", "diff", "-U0"] + ([f"{base}...HEAD"] if base else ["HEAD"]) + ["--", CSS]
    r = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    linhas = [l for l in r.stdout.splitlines() if l[:1] in "+-" and not l.startswith(("+++", "---"))]
    return any(t in l for l in linhas for t in CSS_TRECHOS)


def impacto(arquivos: list[str], base: str | None) -> list[str]:
    achados = [f"- `{a}`: {CONTRATO[a]}" for a in arquivos if a in CONTRATO]
    if CSS in arquivos and css_mexeu(base):
        achados.append(f"- `{CSS}`: cores dos selos (.badge-*) e do tema que o teleprompter copia")
    return achados


def relatorio(achados: list[str]) -> str:
    return "\n".join([
        "ATENÇÃO — contrato com o Sintonia Teleprompter:",
        *achados,
        "Próximo passo: rode o agente `sintonia-guardiao-teleprompter`. Se o teleprompter",
        "precisar mudar, abra o PR em LuizStSantos/Sintonia-Teleprompter na mesma entrega",
        "(ver docs/CONTRATO-TELEPROMPTER.md).",
    ])


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--base", default="origin/main")
    p.add_argument("--files", nargs="*")
    p.add_argument("--hook", action="store_true", help="modo hook PostToolUse do Claude Code")
    a = p.parse_args()

    if a.hook:
        try:
            dados = json.load(sys.stdin)
        except ValueError:
            return
        caminho = (dados.get("tool_input") or {}).get("file_path") or ""
        try:
            rel = Path(caminho).resolve().relative_to(ROOT).as_posix()
        except ValueError:
            return
        achados = impacto([rel], None)
        if achados:
            # PostToolUse: o texto em "additionalContext" chega ao Claude.
            print(json.dumps({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": relatorio(achados)}}, ensure_ascii=False))
        return

    arquivos = a.files if a.files is not None else alterados(a.base)
    achados = impacto(arquivos, None if a.files is not None else a.base)
    print(relatorio(achados) if achados else "Nenhum arquivo do contrato com o Sintonia Teleprompter foi alterado.")


if __name__ == "__main__":
    main()
