import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from pop_docx import gerar_docx
from pop_md import ler_tabela, validar

LIMITE_OUTLINE = 1000000
TIMEOUT = 180
CAMINHOS_SOFFICE = (
    r"C:\Program Files\LibreOffice\program\soffice.exe",
    r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
)


SAIDA_CONVERSAO = 2
SAIDA_ARQUIVO_ABERTO = 3
SAIDA_ARGUMENTOS = 4
SAIDA_ENTRADA = 5


class ErroDeEntrada(Exception):
    pass


class ArquivoAberto(Exception):
    def __init__(self, caminho):
        super().__init__(f"Feche o arquivo '{Path(caminho).name}' (PDF ou Word) e tente de novo.")


def apagar(caminho):
    try:
        Path(caminho).unlink(missing_ok=True)
    except PermissionError:
        raise ArquivoAberto(caminho) from None


def achar_soffice():
    for nome in ("soffice", "soffice.exe"):
        achado = shutil.which(nome)
        if achado:
            return achado
    for caminho in CAMINHOS_SOFFICE:
        if os.path.isfile(caminho):
            return caminho
    return None


def converter_pdf(docx, pasta):
    soffice = achar_soffice()
    if not soffice:
        raise RuntimeError("LibreOffice não encontrado. Instale o LibreOffice para gerar o PDF.")
    docx = Path(docx)
    Path(pasta).mkdir(parents=True, exist_ok=True)
    pdf = Path(pasta) / (docx.stem + ".pdf")
    apagar(pdf)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as perfil:
        comando = [
            soffice,
            f"-env:UserInstallation={Path(perfil).as_uri()}",
            "--headless",
            "--convert-to", "pdf",
            "--outdir", str(pasta),
            str(docx),
        ]
        try:
            exec_ = subprocess.run(comando, capture_output=True, encoding="utf-8", errors="replace", timeout=TIMEOUT)
        except subprocess.TimeoutExpired:
            raise RuntimeError(f"A conversão para PDF passou de {TIMEOUT} segundos e foi cancelada.")
    if exec_.returncode != 0:
        detalhe = (exec_.stderr or exec_.stdout or "").strip()[:300]
        raise RuntimeError(f"O LibreOffice falhou ao converter (código {exec_.returncode}): {detalhe}")
    if not pdf.exists():
        raise RuntimeError(f"O LibreOffice não gerou o PDF esperado: {pdf}")
    return str(pdf)


def nome_arquivo(texto):
    return re.sub(r'[<>:"/\\|?*\x00-\x1f]', "-", texto).strip(" .")


def gerar(md_caminho, titulo, departamento, saida):
    md_caminho = Path(md_caminho)
    try:
        md = md_caminho.read_text(encoding="utf-8")
    except FileNotFoundError:
        raise ErroDeEntrada(f"Não encontrei o arquivo '{md_caminho.name}'.") from None
    except UnicodeDecodeError:
        raise ErroDeEntrada(f"O arquivo '{md_caminho.name}' não está em UTF-8.") from None
    erros = validar(md)
    resultado = {"docx": None, "pdf": None, "bytes": 0, "cabe_no_outline": False, "erros_validacao": erros}
    if any(i["nivel"] == "erro" for i in erros):
        return resultado, 1
    pasta = Path(saida) if saida else md_caminho.parent
    pasta.mkdir(parents=True, exist_ok=True)
    codigo = ler_tabela(md).get("Código", "")
    base = nome_arquivo(f"POP {codigo} - {titulo}")
    docx = pasta / f"{base}.docx"
    try:
        gerar_docx(md, titulo, departamento, str(docx), str(md_caminho.parent))
    except PermissionError:
        raise ArquivoAberto(docx) from None
    except (FileNotFoundError, ValueError) as e:
        raise ErroDeEntrada(str(e)) from None
    pdf = converter_pdf(str(docx), str(pasta))
    tamanho = os.path.getsize(pdf)
    resultado.update(docx=str(docx), pdf=pdf, bytes=tamanho, cabe_no_outline=tamanho <= LIMITE_OUTLINE)
    return resultado, 0


def _main(argv):
    p = argparse.ArgumentParser(description="Gera o .docx e o .pdf do POP a partir do pop.md.")
    p.add_argument("pop_md")
    p.add_argument("--titulo", required=True)
    p.add_argument("--departamento", required=True)
    p.add_argument("--saida")
    try:
        args = p.parse_args(argv)
    except SystemExit as e:
        return SAIDA_ARGUMENTOS if e.code else 0
    try:
        resultado, codigo = gerar(args.pop_md, args.titulo, args.departamento, args.saida)
    except ArquivoAberto as e:
        print(e, file=sys.stderr)
        return SAIDA_ARQUIVO_ABERTO
    except ErroDeEntrada as e:
        print(e, file=sys.stderr)
        return SAIDA_ENTRADA
    except Exception as e:
        print(f"Erro: {e}", file=sys.stderr)
        return SAIDA_CONVERSAO
    print(json.dumps(resultado, ensure_ascii=False, indent=2))
    return codigo


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    sys.exit(_main(sys.argv[1:]))
