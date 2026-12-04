import json
import posixpath
import re
import sys
import zipfile
from pathlib import Path
from xml.etree import ElementTree

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"
PR = "{http://schemas.openxmlformats.org/package/2006/relationships}"
RELS = "word/_rels/document.xml.rels"
ATRIBUTOS_IMAGEM = (R + "embed", R + "id", R + "link")


def _alvos(z: zipfile.ZipFile) -> dict:
    if RELS not in z.namelist():
        return {}
    raiz = ElementTree.fromstring(z.read(RELS))
    return {
        rel.get("Id"): posixpath.normpath(posixpath.join("word", rel.get("Target", ""))).lstrip("/")
        for rel in raiz.iter(PR + "Relationship")
        if rel.get("TargetMode") != "External"
    }


def _midias_em_ordem(z: zipfile.ZipFile, raiz) -> list[str]:
    midias = [n for n in z.namelist() if n.startswith("word/media/") and not n.endswith("/")]
    alvos = _alvos(z)
    usadas = []
    for elemento in raiz.iter():
        for atributo in ATRIBUTOS_IMAGEM:
            alvo = alvos.get(elemento.get(atributo))
            if alvo in midias and alvo not in usadas:
                usadas.append(alvo)
    return usadas + [n for n in midias if n not in usadas]


def extrair_docx(caminho: str, saida: str) -> dict:
    destino = Path(saida)
    destino.mkdir(parents=True, exist_ok=True)
    imagens = []
    with zipfile.ZipFile(caminho) as z:
        raiz = ElementTree.fromstring(z.read("word/document.xml"))
        paragrafos = ["".join(t.text or "" for t in p.iter(W + "t")) for p in raiz.iter(W + "p")]
        for nome in _midias_em_ordem(z, raiz):
            arquivo = destino / re.sub(r"[^\w.\-]", "_", Path(nome).name)
            arquivo.write_bytes(z.read(nome))
            imagens.append(str(arquivo))
    return {"texto": "\n".join(paragrafos), "imagens": imagens}


def main(argv: list[str]) -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if len(argv) != 3:
        print("uso: extrair_docx.py arquivo.docx pasta_saida", file=sys.stderr)
        return 2
    try:
        resultado = extrair_docx(argv[1], argv[2])
    except (OSError, KeyError, zipfile.BadZipFile, ElementTree.ParseError):
        print(
            f"Não foi possível ler o arquivo '{Path(argv[1]).name}'. Se for um Word antigo (.doc) ou estiver "
            "danificado, abra no Word e salve como .docx ou PDF.",
            file=sys.stderr,
        )
        return 1
    print(json.dumps(resultado, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
