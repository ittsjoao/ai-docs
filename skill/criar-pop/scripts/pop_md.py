import json
import re
import sys
from urllib.parse import urlparse, parse_qs

PONTUACAO_FINAL = r"""[.,;:!?"'”’»]*"""
URL = r"""https?://[^\s)\]]*[^\s)\].,;:!?"'”’»]"""
ROTULO_DOMINIO = {
    "suporte.dominioatendimento.com": "Tutorial Domínio",
    "cav.receita.fazenda.gov.br": "e-CAC",
    "sicalc.receita.economia.gov.br": "Sicalc",
    "fgtsdigital.sistema.gov.br": "FGTS Digital",
    "www8.receita.fazenda.gov.br": "Portal do Simples Nacional",
    "www.gov.br": "gov.br",
    "sd.mte.gov.br": "Empregador Web (MTE)",
    "www.sedif.pe.gov.br": "SEDIF-SN",
    "www.youtube.com": "Vídeo",
}
RENOMEIA_SECAO = {
    "RECOMENDAÇÃO POTENCIALIZE": "RECOMENDAÇÕES",
    "LINKS RELACIONADOS": "LINK TUTORIAL",
}
SECOES = [
    "OBJETIVO",
    "MATERIAIS E SISTEMAS NECESSÁRIOS",
    "DOCUMENTOS GERADOS",
    "LINK TUTORIAL",
    "RECOMENDAÇÕES",
    "DESCRIÇÃO",
]
SECAO_OPCIONAL = "OBSERVAÇÕES DO PROCEDIMENTO"
CAMPOS = [
    "Código",
    "Cargo responsável",
    "Periodicidade",
    "Competência",
    "Regime tributário",
    "Complexidade",
]
LINHA_PDF = "📄 **PDF do POP:**"
MARCADOR_ITEM = r"(?:[-*+]|\d+\.|[ivxlc]+\.|[a-z]\.)"
SENSIVEIS = [
    ("CPF", r"\d{3}\.\d{3}\.\d{3}-\d{2}"),
    ("CNPJ", r"\d{2}\.\d{3}\.\d{3}/\d{4}-\d{2}"),
    ("e-mail", r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+"),
    ("senha", r"(?i)\bsenhas?\b"),
    ("valor em reais", r"R\$\s*\d"),
]


def rotulo(url, detalhado=False):
    host = urlparse(url).netloc.lower().rstrip(".")
    base = ROTULO_DOMINIO.get(host, host)
    if detalhado and host == "suporte.dominioatendimento.com":
        chave = parse_qs(urlparse(url).query).get("palavraChave", [""])[0].strip()
        if chave:
            return f"{base}: {chave}"
    return base


def _ligar_pop(match, pops_wiki):
    codigo = f"{match.group(1)}-{match.group(2)}"
    if codigo in pops_wiki:
        return f"[{match.group(0)}]({pops_wiki[codigo]})"
    return match.group(0)


def _linkar_linha(texto, secao_links, pops_wiki):
    for u in dict.fromkeys(re.findall(URL, texto)):
        solta = re.compile(rf"(?<!\]){re.escape(f'({u})')}")
        if len(solta.findall(texto)) > 1:
            partes = solta.split(texto)
            texto = "".join(partes[:-1]).replace("  ", " ") + f"({u})" + partes[-1]
            texto = re.sub(r"\s+;", ";", texto)
    marcador = re.match(rf"^(\s*{MARCADOR_ITEM}\s+)?(.*)$", texto)
    prefixo, corpo = marcador.group(1) or "", marcador.group(2)
    sozinha = re.fullmatch(rf"({URL})({PONTUACAO_FINAL})", corpo.strip())
    if sozinha:
        u = sozinha.group(1)
        return f"{prefixo}[{rotulo(u, True)}]({u}){sozinha.group(2)}"
    if secao_links and "](" not in corpo:
        m = re.fullmatch(rf"(.+?)\s*(?::\s*|\(\s*)({URL})\)?{PONTUACAO_FINAL}\s*", corpo)
        if m:
            return f"{prefixo}[{m.group(1).strip()}]({m.group(2)})"
    corpo = re.sub(rf":({URL})", r": \1", corpo)
    corpo = re.sub(rf"(?<!\])\(({URL})\)", lambda m: f"([{rotulo(m.group(1))}]({m.group(1)}))", corpo)
    corpo = re.sub(
        rf"(?<!\]\()(?<!\()(?<=[:\s])({URL})|^({URL})",
        lambda m: f"[{rotulo(m.group(1) or m.group(2))}]({m.group(1) or m.group(2)})",
        corpo,
    )
    pedacos = re.split(r"(\[[^\]]*\]\([^)]*\))", corpo)
    for i in range(0, len(pedacos), 2):
        pedacos[i] = re.sub(r"\bPOP\s+([A-Z]{3})[-.](\d{2})\b", lambda m: _ligar_pop(m, pops_wiki), pedacos[i])
    return prefixo + "".join(pedacos)


def _remover_blocos_proibidos(linhas):
    saida, i = [], 0
    while i < len(linhas):
        l = linhas[i]
        if re.match(r"^\|\s*(Status no PRIA|POP no PRIA)\s*\|", l):
            i += 1
            continue
        if re.match(r"^\*\*Na planilha Levantamento", l.strip()):
            i += 1
            while i < len(linhas) and not linhas[i].strip():
                i += 1
            while i < len(linhas) and re.match(rf"^\s*{MARCADOR_ITEM}\s+", linhas[i]):
                i += 1
            continue
        if re.match(r"^\*Fonte:.*\*\s*$", l.strip()):
            while saida and not saida[-1].strip():
                saida.pop()
            if saida and saida[-1].strip() == "---":
                saida.pop()
            i += 1
            continue
        saida.append(l)
        i += 1
    while saida and not saida[-1].strip():
        saida.pop()
    return saida


def _largura_recuo(l):
    return len(re.match(r"^[ \t]*", l).group(0).expandtabs(4))


def _recuar_secao(secao, saida):
    larguras = sorted({_largura_recuo(l) for l in secao if l.strip() and _largura_recuo(l) > 0})
    tem_tab = any(l.startswith("\t") or "\t" in l[: len(l) - len(l.lstrip())] for l in secao)
    if tem_tab or any(w % 4 for w in larguras):
        nivel = {w: 4 * (i + 1) for i, w in enumerate(larguras)}
    else:
        nivel = {w: w for w in larguras}
    for l in secao:
        w = _largura_recuo(l)
        saida.append(" " * nivel[w] + l.lstrip(" \t") if l.strip() and w > 0 else l)


def _desalinhar_numeracao(linhas):
    saida, secao = [], []

    def fechar():
        topo = [len(m.group(2)) for l in secao if (m := re.match(r"^()(\d+)\.\s", l))]
        largura = max(topo, default=0)
        for l in secao:
            m = re.match(r"^( +)(\d+)\.\s", l)
            alinhado = m and len(m.group(1)) + len(m.group(2)) == largura
            saida.append(l[len(m.group(1)):] if alinhado else l)

    for l in linhas:
        if l.startswith("#"):
            fechar()
            secao = []
            saida.append(l)
        else:
            secao.append(l)
    fechar()
    return saida


def _normalizar_recuos(linhas):
    saida, secao = [], []
    for l in linhas:
        if l.startswith("#"):
            _recuar_secao(secao, saida)
            secao = []
            saida.append(l)
        else:
            secao.append(l)
    _recuar_secao(secao, saida)
    return saida


def normalizar(md, pops_wiki):
    linhas = _normalizar_recuos(_desalinhar_numeracao(_remover_blocos_proibidos(md.split("\n"))))
    saida, secao = [], ""
    for l in linhas:
        l = re.sub(r"^(\s+)([a-z]|[ivxlc]+)\.\s+", r"\1- \2. ", l)
        if l.startswith("#"):
            marcas = l[: len(l) - len(l.lstrip("#"))]
            titulo = l.lstrip("#").strip()
            novo = RENOMEIA_SECAO.get(titulo.upper())
            if novo:
                l, titulo = f"{marcas} {novo}", novo
            secao = titulo.upper()
            saida.append(l)
            continue
        if "http" in l or "POP " in l:
            l = _linkar_linha(l, secao == "LINK TUTORIAL", pops_wiki)
        saida.append(l)
    return "\n".join(saida) + ("\n" if md.endswith("\n") else "")


def ler_tabela(md):
    campos = {}
    for l in md.split("\n"):
        m = re.match(r"^\|\s*(.+?)\s*\|\s*(.*?)\s*\|\s*$", l)
        if not m or re.fullmatch(r"[-:\s|]+", l) or m.group(1) == "Campo":
            continue
        campos[m.group(1)] = m.group(2)
    return campos


def _secoes(md):
    return [l.lstrip("#").strip().upper() for l in md.split("\n") if re.match(r"^##\s+", l)]


def _corpo_secao(md, nome):
    corpo, dentro = [], False
    for l in md.split("\n"):
        if l.startswith("#"):
            dentro = l.lstrip("#").strip().upper() == nome
        elif dentro:
            corpo.append(l)
    return corpo


def validar(md):
    itens = []

    def add(nivel, regra, detalhe):
        itens.append({"nivel": nivel, "regra": regra, "detalhe": detalhe})

    if any(re.match(r"^#(?:\s|$)", l) for l in md.split("\n")):
        add("erro", "titulo_h1", "O pop.md não leva título com # (o título é um campo separado da página).")

    if any(l.startswith(LINHA_PDF) for l in md.split("\n")):
        add("erro", "linha_pdf", "O pop.md não leva a linha do PDF; ela é adicionada só na publicação.")

    achadas = _secoes(md)
    for nome in SECOES:
        if nome not in achadas:
            add("erro", "secao_ausente", f"Seção obrigatória ausente: {nome}.")
    presentes = [s for s in achadas if s in SECOES or s == SECAO_OPCIONAL]
    esperado = [s for s in SECOES + [SECAO_OPCIONAL] if s in presentes]
    if presentes != esperado:
        add("erro", "secao_ordem", "Seções fora de ordem. Ordem esperada: " + ", ".join(esperado) + ".")

    tabela = ler_tabela(md)
    for campo in CAMPOS:
        if not tabela.get(campo):
            add("erro", "campo_ausente", f"Campo obrigatório ausente ou vazio na tabela: {campo}.")

    sem_links = re.sub(r"\[[^\]]*\]\([^)]*\)", "", md)
    for u in dict.fromkeys(re.findall(URL, sem_links)):
        add("erro", "url_solta", f"URL fora de link markdown: {u}")

    if "DESCRIÇÃO" in achadas:
        corpo = [l for l in _corpo_secao(md, "DESCRIÇÃO") if l.strip()]
        ultimo = re.sub(rf"^\s*{MARCADOR_ITEM}\s+", "", corpo[-1]).strip() if corpo else ""
        if ultimo != "Fim do processo.":
            add("erro", "fim_do_processo", "O último item da DESCRIÇÃO deve ser: Fim do processo.")

    for nome, padrao in SENSIVEIS:
        achados = re.findall(padrao, md)
        if achados:
            add("aviso", "dado_sensivel", f"Possível {nome} no texto ({len(achados)} ocorrência(s)); remova dados pessoais.")
    return itens


def _main(argv):
    if len(argv) < 2 or argv[0] not in ("normalizar", "validar"):
        print("uso: pop_md.py normalizar pop.md [--pops-wiki pops.json] | validar pop.md", file=sys.stderr)
        return 2
    comando, caminho = argv[0], argv[1]
    with open(caminho, encoding="utf-8") as f:
        md = f.read()
    if comando == "normalizar":
        pops = {}
        if "--pops-wiki" in argv:
            with open(argv[argv.index("--pops-wiki") + 1], encoding="utf-8") as f:
                pops = json.load(f)
        with open(caminho, "w", encoding="utf-8", newline="\n") as f:
            f.write(normalizar(md, pops))
        return 0
    itens = validar(md)
    print(json.dumps(itens, ensure_ascii=False, indent=2))
    return 1 if any(i["nivel"] == "erro" for i in itens) else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    sys.exit(_main(sys.argv[1:]))
