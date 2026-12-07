import argparse
import json
import re
import sys
from pathlib import Path


def proximo_codigo(prefixo, usados_wiki, reservados):
    prefixo = prefixo.strip().upper()
    padrao = re.compile(rf"^{re.escape(prefixo)}-(\d{{2,}})$")
    numeros = [
        int(achado.group(1))
        for codigo in [*usados_wiki, *reservados]
        if (achado := padrao.match(codigo.strip().upper()))
    ]
    return f"{prefixo}-{max(numeros, default=0) + 1:02d}"


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description="Sugere o proximo codigo livre de POP")
    parser.add_argument("prefixo")
    parser.add_argument("--wiki", default="", help="codigos ja usados na wiki, separados por virgula")
    parser.add_argument("--reservados", default=None, help="caminho do codigos_reservados.json")
    argumentos = parser.parse_args()

    caminho = Path(argumentos.reservados) if argumentos.reservados else (
        Path(__file__).resolve().parent.parent / "dados" / "codigos_reservados.json"
    )
    reservados = json.loads(caminho.read_text(encoding="utf-8"))["codigos"]
    usados = [c.strip() for c in argumentos.wiki.split(",") if c.strip()]
    print(proximo_codigo(argumentos.prefixo, usados, reservados))


if __name__ == "__main__":
    main()
