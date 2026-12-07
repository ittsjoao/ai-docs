import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

CURL = r"C:\Windows\System32\curl.exe"
TEMPO_CURL = 120
TEMPO_LIMITE = 150
CURL_ESTOUROU_TEMPO = 28
TEMPO_ESGOTADO = f"tempo esgotado: o envio do PDF passou de {TEMPO_CURL} segundos sem resposta da wiki."


def montar_comando(resp: dict, pdf: str) -> list[str]:
    cmd = [CURL, "-s", "-o", "NUL", "-w", "%{http_code}", "-X", "POST"]
    for chave, valor in resp["form"].items():
        cmd += ["--form-string", f"{chave}={valor}"]
    return cmd + ["-F", f"file=@{pdf}", resp["uploadUrl"]]


def enviar(resp: dict, pdf: str) -> dict:
    with tempfile.TemporaryDirectory() as pasta:
        local = os.path.join(pasta, "anexo.pdf")
        shutil.copyfile(pdf, local)
        corpo = os.path.join(pasta, "resposta.txt")
        cmd = montar_comando(resp, local)
        cmd[cmd.index("NUL")] = corpo
        cmd[1:1] = ["--max-time", str(TEMPO_CURL)]
        resultado = {"http": 0, "url": resp.get("attachment", {}).get("url")}
        try:
            proc = subprocess.run(cmd, capture_output=True, timeout=TEMPO_LIMITE)
        except subprocess.TimeoutExpired:
            return {**resultado, "erro": TEMPO_ESGOTADO}
        if proc.returncode == CURL_ESTOUROU_TEMPO:
            return {**resultado, "erro": TEMPO_ESGOTADO}
        saida = proc.stdout.decode("ascii", "ignore").strip()
        http = int(saida) if saida.isdigit() else 0
        resultado["http"] = http
        if http != 204:
            texto = Path(corpo).read_bytes().decode("utf-8", "replace") if os.path.exists(corpo) else ""
            texto = texto.strip() or proc.stderr.decode("utf-8", "replace").strip()
            resultado["erro"] = texto[:500]
        return resultado


def main(argv: list[str]) -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if len(argv) != 3:
        print("uso: anexar.py resposta.json arquivo.pdf", file=sys.stderr)
        return 2
    try:
        resp = json.loads(Path(argv[1]).read_text(encoding="utf-8"))
        tamanho = Path(argv[2]).stat().st_size
    except (OSError, ValueError) as e:
        print(f"Não foi possível ler os arquivos: {e}", file=sys.stderr)
        return 1
    limite = resp.get("maxUploadSize")
    if limite and tamanho > limite:
        print(f"O PDF tem {tamanho} bytes e passa do limite de {limite} bytes do Outline.", file=sys.stderr)
        return 1
    resultado = enviar(resp, argv[2])
    print(json.dumps(resultado, ensure_ascii=False))
    return 0 if resultado["http"] == 204 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
