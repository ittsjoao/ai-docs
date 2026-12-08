import json
import os
import re
import struct
import sys
import zipfile
from xml.sax.saxutils import escape

from pop_md import ler_tabela

MODELO_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "modelo")
MODELO_DOCX = os.path.join(MODELO_DIR, "modelo_pop.docx")
MODELO_JSON = os.path.join(MODELO_DIR, "modelo.json")
CAMPO_DA_TABELA = {
    "Cargo Responsável": "Cargo responsável",
    "Periodicidade": "Periodicidade",
    "Complexidade": "Complexidade",
    "Competência": "Competência",
    "Regime Tributário": "Regime tributário",
}
SEM_VALOR = "—"
LARGURA_MAX_EMU = int(6.3 * 914400)
EMU_POR_PX = 9525
DOCPR_BASE = 100
NUM_ORDENADA = 2
NUM_BASE = 100

T_RX = re.compile(r'(<w:t xml:space="preserve">)([^<]*)(</w:t>)')
INLINE_RX = re.compile(r"(\*\*.+?\*\*|\[[^\]]+\]\([^)\s]+\))")
LINK_RX = re.compile(r"\[([^\]]+)\]\(([^)\s]+)\)")
IMAGEM_RX = re.compile(r"!\[([^\]]*)\]\(\s*([^)]+?)\s*\)")
IMAGEM_NO_TEXTO_RX = re.compile(r"!\[[^\]]*\]\(")
ESCAPE_MD_RX = re.compile(r"\\([\\`*_{}\[\]()#+\-.!|>])")
ROTULO_RX = re.compile(r"[^:\[*]{1,44}:\s+")
ROTULO_PALAVRA_RX = re.compile(r"(?:Obs\.?|Caso|Se)\b")
OBS_RX = re.compile(r"Obs(?:\b|ervaç)")
ITEM_OL_RX = re.compile(r"(?:\d+|[ivxlc]+|[a-z])[.)]\s+(.*)")
ITEM_UL_RX = re.compile(r"[-*+]\s+(.*)")
ROTULO_SUBITEM_RX = re.compile(r"(?:[a-z]|[ivxlc]+)\.\s+")

RPR = '<w:rPr>{}<w:color w:val="2B2B2B"/><w:sz w:val="21"/><w:szCs w:val="21"/></w:rPr>'
RPR_OBS = '<w:rPr>{}<w:i/><w:iCs/><w:color w:val="666666"/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr>'
RPR_LINK = '<w:rPr><w:color w:val="001C4D"/><w:sz w:val="21"/><w:szCs w:val="21"/><w:u w:val="single"/></w:rPr>'
NEGRITO = "<w:b/><w:bCs/>"
P_HEADING = ('<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:color="000000" w:sz="6"/></w:pBdr>'
             '<w:spacing w:after="130" w:before="260"/></w:pPr><w:r><w:rPr><w:b/><w:bCs/><w:color w:val="001C4D"/>'
             '<w:sz w:val="23"/><w:szCs w:val="23"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>')
PPR_TEXT = '<w:spacing w:after="120"/><w:jc w:val="left"/>'
PPR_LISTA = ('<w:pStyle w:val="ListParagraph"/><w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{}"/></w:numPr>'
             '<w:spacing w:after="{}"/><w:jc w:val="left"/>')
PPR_LINK = '<w:spacing w:after="60"/>'
PPR_OBS = '<w:spacing w:after="90"/><w:ind w:left="{}"/><w:jc w:val="left"/>'
PPR_IMAGEM = '<w:spacing w:before="120" w:after="120"/><w:jc w:val="center"/>'
P_PAGEBREAK = '<w:p><w:r><w:br w:type="page"/></w:r></w:p>'
REL = '<Relationship Id="{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{}" Target="{}"{}/>'
IMAGEM = ('<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/>'
          '<wp:effectExtent l="0" t="0" r="0" b="0"/><wp:docPr id="{id}" name="Imagem {id}" descr="{descr}"/>'
          '<wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
          'noChangeAspect="1"/></wp:cNvGraphicFramePr><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">'
          '<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">'
          '<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr>'
          '<pic:cNvPr id="{id}" name="Imagem {id}" descr="{descr}"/><pic:cNvPicPr><a:picLocks noChangeAspect="1"/>'
          '</pic:cNvPicPr></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch>'
          '</pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>'
          '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>'
          '</wp:inline></w:drawing></w:r>')
NUM = ('<w:num w:numId="{}"><w:abstractNumId w:val="2"/><w:lvlOverride w:ilvl="0">'
       '<w:startOverride w:val="1"/></w:lvlOverride></w:num>')
TIPO_IMAGEM = {"png": "image/png", "jpg": "image/jpeg", "jpeg": "image/jpeg"}
LARGURA_TABELA_DXA = 9000
RECUO_TABELA_DXA = 720
BORDA = '<w:{} w:val="single" w:sz="4" w:space="0" w:color="BFBFBF"/>'
CELULA_SEP_RX = re.compile(r"(?<!\\)\|")
SEPARADOR_TABELA_RX = re.compile(r"\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?")


def esc(texto):
    return escape(texto, {'"': "&quot;"})


def codigo_doc(codigo):
    return codigo.replace("-", ".") if codigo else SEM_VALOR


def tamanho_imagem(dados):
    if dados.startswith(b"\x89PNG\r\n\x1a\n"):
        return struct.unpack(">II", dados[16:24])
    if dados.startswith(b"\xff\xd8"):
        i = 2
        while i + 9 < len(dados):
            if dados[i] != 0xFF:
                i += 1
                continue
            marcador = dados[i + 1]
            if marcador in (0xD8, 0x01) or 0xD0 <= marcador <= 0xD7 or marcador == 0xFF:
                i += 1 if marcador == 0xFF else 2
                continue
            if 0xC0 <= marcador <= 0xCF and marcador not in (0xC4, 0xC8, 0xCC):
                altura, largura = struct.unpack(">HH", dados[i + 5:i + 9])
                return largura, altura
            i += 2 + struct.unpack(">H", dados[i + 2:i + 4])[0]
    raise ValueError("Imagem inválida: use PNG ou JPG.")


class Doc:
    def __init__(self, base_imagens):
        self.base_imagens = base_imagens or os.getcwd()
        self.links = []
        self.imagens = []
        self.nums_ordenados = []
        self.num_secao = None

    def num_da_secao(self):
        if self.num_secao is None:
            self.num_secao = NUM_BASE + len(self.nums_ordenados) if self.nums_ordenados else NUM_ORDENADA
            self.nums_ordenados.append(self.num_secao)
        return self.num_secao

    def run(self, texto, negrito=False, obs=False):
        rpr = (RPR_OBS if obs else RPR).format(NEGRITO if negrito else "")
        texto = esc(ESCAPE_MD_RX.sub(r"\1", texto))
        return f'<w:r>{rpr}<w:t xml:space="preserve">{texto}</w:t></w:r>'

    def link(self, texto, url):
        rid = f"rIdPopLink{len(self.links) + 1}"
        self.links.append((rid, url))
        texto = esc(ESCAPE_MD_RX.sub(r"\1", texto))
        return f'<w:hyperlink w:history="1" r:id="{rid}"><w:r>{RPR_LINK}<w:t xml:space="preserve">{texto}</w:t></w:r></w:hyperlink>'

    def inline(self, texto, obs=False):
        texto = re.sub(r"^Obs:", "Obs.:", texto)
        out = []
        m = ROTULO_RX.match(texto)
        if m and ROTULO_PALAVRA_RX.match(texto):
            out.append(self.run(m.group(0), True, obs))
            texto = texto[m.end():]
        for i, pedaco in enumerate(INLINE_RX.split(texto)):
            if not pedaco:
                continue
            link = LINK_RX.fullmatch(pedaco) if i % 2 else None
            if link:
                out.append(self.link(link.group(1), link.group(2)))
            elif i % 2:
                out.append(self.run(pedaco[2:-2], True, obs))
            else:
                out.append(self.run(pedaco, obs=obs))
        return "".join(out)

    def par(self, ppr, texto, obs=False):
        return f"<w:p><w:pPr>{ppr}</w:pPr>{self.inline(texto, obs)}</w:p>"

    def imagem(self, legenda, arquivo):
        caminho = os.path.join(self.base_imagens, arquivo)
        if not os.path.isfile(caminho):
            raise FileNotFoundError(f"Imagem não encontrada: {caminho}")
        ext = os.path.splitext(arquivo)[1].lower().lstrip(".")
        if ext not in TIPO_IMAGEM:
            raise ValueError(f"Formato de imagem não suportado: {arquivo} (use PNG ou JPG).")
        with open(caminho, "rb") as f:
            dados = f.read()
        largura, altura = tamanho_imagem(dados)
        cx, cy = largura * EMU_POR_PX, altura * EMU_POR_PX
        if cx > LARGURA_MAX_EMU:
            cx, cy = LARGURA_MAX_EMU, int(cy * LARGURA_MAX_EMU / cx)
        n = len(self.imagens) + 1
        rid, nome = f"rIdPopImg{n}", f"pop_imagem{n}.{ext}"
        self.imagens.append((rid, nome, ext, dados))
        desenho = IMAGEM.format(cx=cx, cy=cy, id=DOCPR_BASE + n, descr=esc(legenda), rid=rid)
        return f"<w:p><w:pPr>{PPR_IMAGEM}</w:pPr>{desenho}</w:p>"

    def tabela(self, linhas, recuo):
        """Tabela em Markdown (`| a | b |`), também dentro de um passo: recuada com ele e sem
        quebrar a numeração da lista. A primeira linha é o cabeçalho, em negrito."""
        def celulas(s):
            partes = [c.strip() for c in CELULA_SEP_RX.split(s.strip().strip("|"))]
            return [c.replace("\\|", "|").replace("`", "") for c in partes]
        linhas = [celulas(s) for s in linhas if not SEPARADOR_TABELA_RX.fullmatch(s.strip())]
        colunas = max(len(c) for c in linhas)
        recuo_dxa = RECUO_TABELA_DXA * recuo
        largura = (LARGURA_TABELA_DXA - recuo_dxa) // colunas
        bordas = "".join(BORDA.format(lado) for lado in ("top", "left", "bottom", "right", "insideH", "insideV"))
        grade = "".join(f'<w:gridCol w:w="{largura}"/>' for _ in range(colunas))
        out = [f'<w:tbl><w:tblPr><w:tblW w:w="{largura * colunas}" w:type="dxa"/>'
               f'<w:tblInd w:w="{recuo_dxa}" w:type="dxa"/><w:tblBorders>{bordas}</w:tblBorders>'
               '<w:tblLayout w:type="fixed"/><w:tblCellMar><w:left w:w="80" w:type="dxa"/>'
               f'<w:right w:w="80" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>{grade}</w:tblGrid>']
        for i, linha in enumerate(linhas):
            out.append("<w:tr>")
            for c in linha + [""] * (colunas - len(linha)):
                fundo = '<w:shd w:val="clear" w:color="auto" w:fill="EEF2F7"/>' if i == 0 else ""
                texto = self.run(c.replace("**", ""), True) if i == 0 else self.inline(c)
                out.append(f'<w:tc><w:tcPr><w:tcW w:w="{largura}" w:type="dxa"/>{fundo}</w:tcPr>'
                           f'<w:p><w:pPr><w:spacing w:before="20" w:after="20"/></w:pPr>{texto}</w:p></w:tc>')
            out.append("</w:tr>")
        # parágrafo vazio depois: o passo seguinte não cola na borda da tabela
        out.append('</w:tbl><w:p><w:pPr><w:spacing w:after="60"/></w:pPr></w:p>')
        return "".join(out)

    def corpo(self, md):
        out, secao, raiz = [], None, None
        tabela, recuo_tabela = [], 0
        for linha in md.replace("\r", "").split("\n") + [""]:
            s = linha.strip()
            if secao is not None and s.startswith("|"):
                if not tabela:
                    recuo_tabela = (len(linha) - len(linha.lstrip(" "))) // 4
                tabela.append(s)
                continue
            if tabela:
                out.append(self.tabela(tabela, recuo_tabela))
                tabela = []
            if s.startswith("#"):
                secao = s.lstrip("#").strip().upper()
                raiz, self.num_secao = None, None
                if secao == "DESCRIÇÃO":
                    out.append(P_PAGEBREAK)
                out.append(P_HEADING.format(esc(secao)))
                continue
            if secao is None or not s or s == "---":
                continue
            recuo = (len(linha) - len(linha.lstrip(" "))) // 4
            ol, ul = ITEM_OL_RX.fullmatch(s), ITEM_UL_RX.fullmatch(s)
            texto = (ol or ul).group(1) if (ol or ul) else s
            if (ol or ul) and (recuo == 0 or raiz is None):
                raiz = "ol" if ol else "ul"
            if raiz == "ol" and ul:
                texto = ROTULO_SUBITEM_RX.sub("", texto, count=1)
            imagem = IMAGEM_RX.fullmatch(texto)
            if imagem:
                out.append(self.imagem(imagem.group(1), imagem.group(2)))
                continue
            if IMAGEM_NO_TEXTO_RX.search(texto):
                raise ValueError(f"Imagem deve ficar sozinha na linha: {s}")
            if secao == "OBSERVAÇÕES DO PROCEDIMENTO" and (ol or ul):
                out.append(self.par(PPR_TEXT, texto))
                continue
            if secao == "LINK TUTORIAL":
                marcador = self.run("• ") if LINK_RX.search(texto) else ""
                out.append(f"<w:p><w:pPr>{PPR_LINK}</w:pPr>{marcador}{self.inline(texto)}</w:p>")
                continue
            if OBS_RX.match(texto):
                out.append(self.par(PPR_OBS.format(2050 if recuo <= 1 else 2590), texto, obs=True))
                continue
            if ol or ul:
                num, espaco = (self.num_da_secao(), 90) if raiz == "ol" else (1, 60)
                out.append(self.par(PPR_LISTA.format(min(recuo, 3), num, espaco), texto))
            else:
                raiz = None
                out.append(self.par(PPR_TEXT, s))
        return "".join(out)


def montar_prefixo(prefixo, modelo, meta):
    textos = [m.group(2) for m in T_RX.finditer(prefixo)]
    novos = list(textos)
    for i, t in enumerate(textos):
        anterior = textos[i - 1] if i else ""
        if t.startswith("POP - "):
            novos[i] = "POP - " + esc(meta["codigo"])
            novos[i - 1] = esc(meta["Departamento"])
        elif t == esc(modelo["titulo"]):
            novos[i] = esc(meta["titulo"])
        elif anterior in modelo["rotulos"]:
            novos[i] = esc(meta[anterior])
    it = iter(novos)
    return T_RX.sub(lambda m: m.group(1) + next(it) + m.group(3), prefixo)


def _trocar_texto(celula, texto):
    return T_RX.sub(lambda m: m.group(1) + esc(texto) + m.group(3), celula, count=1)


def linha_prazos(prefixo, prazos):
    if not prazos:
        return prefixo
    inicio = prefixo.rfind("<w:tr>")
    fim = prefixo.rfind("</w:tbl>")
    celulas = re.findall(r"<w:tc>.*?</w:tc>", prefixo[inicio:fim])
    colunas = len(celulas)
    largura = sum(int(w) for w in re.findall(r'<w:tcW w:type="dxa" w:w="(\d+)"/>', prefixo[inicio:fim])[1:])
    rotulo = _trocar_texto(celulas[0], "Prazos")
    valor = re.sub(r'<w:tcW w:type="dxa" w:w="\d+"/>',
                   f'<w:tcW w:type="dxa" w:w="{largura}"/><w:gridSpan w:val="{colunas - 1}"/>', celulas[1], count=1)
    valor = _trocar_texto(valor, prazos)
    return prefixo[:fim] + f"<w:tr>{rotulo}{valor}</w:tr>" + prefixo[fim:]


def _rels(xml, doc):
    novos = [REL.format(rid, "hyperlink", esc(url), ' TargetMode="External"') for rid, url in doc.links]
    novos += [REL.format(rid, "image", f"media/{nome}", "") for rid, nome, _, _ in doc.imagens]
    return xml.replace("</Relationships>", "".join(novos) + "</Relationships>")


def _numbering(xml, doc):
    extras = "".join(NUM.format(n) for n in doc.nums_ordenados if n != NUM_ORDENADA)
    return xml.replace("</w:numbering>", extras + "</w:numbering>")


def _content_types(xml, doc):
    for ext in sorted({ext for _, _, ext, _ in doc.imagens}):
        if f'Extension="{ext}"' not in xml:
            xml = xml.replace("</Types>", f'<Default ContentType="{TIPO_IMAGEM[ext]}" Extension="{ext}"/></Types>')
    return xml


def gerar_docx(md, titulo, departamento, destino, base_imagens=None):
    with open(MODELO_JSON, encoding="utf-8") as f:
        modelo = json.load(f)
    with zipfile.ZipFile(MODELO_DOCX) as z:
        partes = [(i, z.read(i.filename)) for i in z.infolist()]
    tabela = ler_tabela(md)
    meta = {"titulo": titulo, "codigo": codigo_doc(tabela.get("Código")), "Departamento": departamento or SEM_VALOR}
    meta.update({rotulo: tabela.get(campo) or SEM_VALOR for rotulo, campo in CAMPO_DA_TABELA.items()})

    doc = Doc(base_imagens)
    corpo = doc.corpo(md)
    troca = {
        ">" + esc(modelo["titulo"]) + "<": ">" + esc(titulo) + "<",
        "Código: " + modelo["codigo"]: "Código: " + esc(meta["codigo"]),
    }
    saida = []
    for info, dados in partes:
        nome = info.filename
        if nome == "word/document.xml":
            xml = dados.decode("utf-8")
            fim = xml.rfind("<w:sectPr>")
            prefixo = linha_prazos(montar_prefixo(xml[:fim], modelo, meta), tabela.get("Prazos", "").strip())
            dados = (prefixo + corpo + xml[fim:]).encode("utf-8")
        elif nome == "word/_rels/document.xml.rels":
            dados = _rels(dados.decode("utf-8"), doc).encode("utf-8")
        elif nome == "word/numbering.xml":
            dados = _numbering(dados.decode("utf-8"), doc).encode("utf-8")
        elif nome == "[Content_Types].xml":
            dados = _content_types(dados.decode("utf-8"), doc).encode("utf-8")
        elif nome == "word/header1.xml":
            xml = dados.decode("utf-8")
            for antes, depois in troca.items():
                xml = xml.replace(antes, depois)
            dados = xml.encode("utf-8")
        elif nome == "docProps/core.xml":
            dados = re.sub(r"<dc:title>[^<]*</dc:title>", f"<dc:title>{esc(titulo)}</dc:title>", dados.decode("utf-8")).encode("utf-8")
        saida.append((nome, dados))
    saida += [(f"word/media/{nome}", dados) for _, nome, _, dados in doc.imagens]

    os.makedirs(os.path.dirname(os.path.abspath(destino)), exist_ok=True)
    with zipfile.ZipFile(destino, "w", zipfile.ZIP_DEFLATED) as z:
        for nome, dados in saida:
            z.writestr(nome, dados)


def _main(argv):
    if len(argv) < 4:
        print("uso: pop_docx.py pop.md \"Título\" Departamento destino.docx [pasta_imagens]", file=sys.stderr)
        return 2
    with open(argv[0], encoding="utf-8") as f:
        md = f.read()
    gerar_docx(md, argv[1], argv[2], argv[3], argv[4] if len(argv) > 4 else os.path.dirname(os.path.abspath(argv[0])))
    return 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    sys.exit(_main(sys.argv[1:]))
