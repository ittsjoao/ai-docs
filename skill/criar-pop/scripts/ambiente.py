import json
import os
import sys

from gerar_pdf import achar_soffice

CURL = r"C:\Windows\System32\curl.exe"
FLAGS = "-e --silent --accept-package-agreements --accept-source-agreements"
WINGET = {
    "libreoffice": f"winget install --id TheDocumentFoundation.LibreOffice {FLAGS}",
    "python": f"winget install --id Python.Python.3.12 {FLAGS}",
}


def versao_python():
    return tuple(sys.version_info[:3])


def achar_curl():
    return CURL if os.path.isfile(CURL) else None


def relatorio():
    versao = versao_python()
    python_ok = versao >= (3, 10)
    soffice = achar_soffice()
    curl = achar_curl()
    faltando = []
    if not python_ok:
        faltando.append("python")
    if not soffice:
        faltando.append("libreoffice")
    if not curl:
        faltando.append("curl")
    return {
        "python": ".".join(str(n) for n in versao),
        "python_ok": python_ok,
        "soffice": soffice,
        "curl": curl,
        "faltando": faltando,
        "comandos_instalacao": {n: WINGET[n] for n in faltando if n in WINGET},
    }


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    print(json.dumps(relatorio(), ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
