// O pop.md em HTML para o painel: só o Markdown que o padrão do POP usa, sempre escapado.
import { esc } from "./texto.js";

type Lista = "ol" | "ul";

const RE_ITEM = /^( *)(\d+\.|[-*]) +(.*)$/;
const RE_TITULO = /^(#{1,6}) +(.*)$/;
const RE_LINHA = /^ {0,3}([-*_])( *\1){2,} *$/;
const RE_SEPARADOR = /^\|? *:?-+:? *(\| *:?-+:? *)*\|? *$/;
const RE_INLINE = /!\[([^\]]*)\]\(([^)\s]*)\)|\[([^\]]+)\]\(([^)\s]+)\)|\*\*(.+?)\*\*|`([^`]+)`/g;
/** Imagem sozinha na linha (o padrão do POP põe o print como subnível do passo). */
const RE_IMAGEM = /^!\[([^\]]*)\]\(([^)\s]*)\)$/;
const RE_DESCRICAO = /^DESCRI[ÇC][ÃA]O$/i;
/** Último passo da DESCRIÇÃO: não pede print. */
const RE_FIM = /^Fim do processo\.?$/i;

/**
 * Desenha o print da sessão no POP. `legenda` já vem escapada; `passo` é o número do passo da
 * DESCRIÇÃO acima, quando há um.
 */
export type Figura = (rel: string, passo: number | undefined, legenda: string) => string;

/** Marcação que o app troca pela imagem (comando `print`). */
export const figuraPadrao: Figura = (rel, passo, legenda) =>
  `<figure class="print-pop" data-print="${esc(rel)}"${passo === undefined ? "" : ` data-passo="${passo}"`}><span class="print-carregando">${legenda}</span></figure>`;

/** `crops/…` ou `shots/…` dentro da pasta da sessão (mais estrita que o `caminho_de_print_valido` do Rust: recusa também `.` e segmento vazio). */
export function printDaSessao(rel: string): boolean {
  if (/[\\:]/.test(rel)) return false;
  const [pasta, ...resto] = rel.split("/");
  return (pasta === "crops" || pasta === "shots") && resto.length > 0 && resto.every((c) => c !== "" && c !== "." && c !== "..");
}

/** Negrito, código, links e imagens; o resto do texto escapado. */
function inline(s: string): string {
  let out = "";
  let i = 0;
  for (const m of s.matchAll(RE_INLINE)) {
    out += esc(s.slice(i, m.index));
    i = m.index! + m[0].length;
    const [, alt, , rotulo, url, negrito, codigo] = m;
    if (alt !== undefined) out += `<span class="img-ref">Imagem: ${esc(alt || "sem descrição")}</span>`;
    else if (rotulo !== undefined) {
      // só http(s), sem href: o WebView nunca abre a URL sozinho (nem no clique do meio); quem abre é o abrir_link
      out += /^https?:\/\//.test(url) ? `<a data-link="${esc(url)}" role="link" tabindex="0">${inline(rotulo)}</a>` : inline(rotulo);
    } else if (negrito !== undefined) out += `<strong>${inline(negrito)}</strong>`;
    else out += `<code>${esc(codigo)}</code>`;
  }
  return out + esc(s.slice(i));
}

const celulas = (l: string) => l.trim().replace(/^\|/, "").replace(/\|$/, "").split("|").map((c) => c.trim());

/** Campo → valor da tabela de campos do POP (primeira tabela), sem a marcação. */
export function camposPop(md: string): Record<string, string> {
  const out: Record<string, string> = {};
  const linhas = md.split(/\r?\n/);
  const ini = linhas.findIndex((l) => l.trim().startsWith("|"));
  if (ini < 0) return out;
  for (let i = ini + 2; i < linhas.length && linhas[i].trim().startsWith("|"); i++) {
    const [k, v] = celulas(linhas[i]).map((c) => c.replace(/\*\*/g, ""));
    if (k) out[k] = v ?? "";
  }
  return out;
}

/** Passos da DESCRIÇÃO que já têm uma imagem sozinha na linha (da sessão ou não), com a mesma contagem do `markdownPop`. */
function passosComImagem(linhas: string[]): Set<number> {
  const com = new Set<number>();
  let passo: number | undefined;
  let descricao = false;
  for (const l of linhas) {
    const it = RE_ITEM.exec(l);
    const t = RE_TITULO.exec(l);
    if (it && !RE_LINHA.test(l)) {
      if (/\d/.test(it[2]) && Math.round(it[1].length / 4) === 0) passo = parseInt(it[2], 10);
    } else if (t) {
      passo = undefined;
      descricao = RE_DESCRICAO.test(t[2].trim());
    } else if (descricao && passo !== undefined && RE_IMAGEM.test(l.trim())) com.add(passo);
  }
  return com;
}

/**
 * HTML escapado do pop.md: citação, tabela, `---`, títulos, listas aninhadas (4 espaços), negrito,
 * links e os prints da sessão (desenhados por `figura`). `semPrint`, quando vem, desenha o que vai
 * no fim de cada passo da DESCRIÇÃO que ainda não tem imagem (menos o "Fim do processo.").
 */
export function markdownPop(md: string, figura: Figura = figuraPadrao, semPrint?: (passo: number) => string): string {
  const linhas = md.replace(/\r\n?/g, "\n").split("\n");
  const comImagem = semPrint ? passosComImagem(linhas) : new Set<number>();
  let descricao = false;
  const out: string[] = [];
  const pilha: Lista[] = [];
  let paragrafo: string[] = [];
  /** Número do último passo da lista numerada de fora; o título encerra a contagem. */
  let passo: number | undefined;

  /** A linha é só um print da sessão: a figura dele; senão `null`. */
  const comoFigura = (l: string): string | null => {
    const m = RE_IMAGEM.exec(l.trim());
    if (!m || !printDaSessao(m[2])) return null;
    return figura(m[2], passo, esc(m[1] || (passo === undefined ? "Print" : `Print do passo ${passo}`)));
  };

  const fecharParagrafo = () => {
    if (paragrafo.length) out.push(`<p>${paragrafo.map(inline).join("<br>")}</p>`);
    paragrafo = [];
  };
  const fecharListas = (ate = 0) => {
    while (pilha.length > ate) out.push(`</li></${pilha.pop()}>`);
  };
  /** Passo da DESCRIÇÃO sem imagem cujo item ainda está aberto: o gancho entra quando ele fecha. */
  let semImagem: number | undefined;
  /** O passo de fora vai fechar: o gancho entra depois dos subitens e das linhas recuadas, ainda dentro dele. */
  const fecharPasso = () => {
    if (semImagem === undefined) return;
    fecharListas(1);
    out.push(semPrint!(semImagem));
    semImagem = undefined;
  };

  const item = (nivel: number, tipo: Lista, numero: number, texto: string) => {
    if (pilha.length > nivel + 1) fecharListas(nivel + 1);
    if (pilha.length === nivel + 1) {
      if (pilha[nivel] === tipo) {
        out.push(`</li><li>${inline(texto)}`);
        return;
      }
      fecharListas(nivel);
    }
    while (pilha.length < nivel + 1) {
      const t: Lista = pilha.length === nivel ? tipo : "ul";
      // lista numerada interrompida (imagem, recado) recomeça no número escrito
      const inicio = t === "ol" && pilha.length === nivel && numero > 1 ? ` start="${numero}"` : "";
      out.push(`<${t}${inicio}>`);
      pilha.push(t);
      if (pilha.length < nivel + 1) out.push("<li>");
    }
    out.push(`<li>${inline(texto)}`);
  };

  for (let i = 0; i < linhas.length; i++) {
    const l = linhas[i];
    if (!l.trim()) { fecharParagrafo(); continue; }

    const it = RE_ITEM.exec(l);
    if (it && !RE_LINHA.test(l)) {
      fecharParagrafo();
      const nivel = Math.round(it[1].length / 4);
      const numerada = /\d/.test(it[2]);
      const numero = numerada ? parseInt(it[2], 10) : 0;
      if (nivel === 0) fecharPasso();
      if (numerada && nivel === 0) passo = numero;
      item(nivel, numerada ? "ol" : "ul", numero, it[3]);
      if (semPrint && descricao && numerada && nivel === 0 && !comImagem.has(numero) && !RE_FIM.test(it[3].trim())) semImagem = numero;
      continue;
    }
    // linha recuada dentro de uma lista: continua o item aberto
    if (pilha.length && /^\s/.test(l)) {
      out.push(comoFigura(l) ?? `<br>${inline(l.trim())}`);
      continue;
    }

    fecharParagrafo();
    fecharPasso();
    fecharListas();
    const f = comoFigura(l);
    if (f) { out.push(f); continue; }

    const t = RE_TITULO.exec(l);
    if (t) {
      passo = undefined;
      descricao = RE_DESCRICAO.test(t[2].trim());
      const n = Math.min(Math.max(t[1].length, 2), 4); // o h1 é o título da página, fora do corpo
      out.push(`<h${n}>${inline(t[2])}</h${n}>`);
    } else if (RE_LINHA.test(l)) {
      out.push("<hr>");
    } else if (l.startsWith(">")) {
      const citacao: string[] = [];
      for (; i < linhas.length && linhas[i].startsWith(">"); i++) citacao.push(linhas[i].replace(/^> ?/, ""));
      i--;
      out.push(`<blockquote>${citacao.filter((c) => c.trim()).map((c) => `<p>${inline(c)}</p>`).join("")}</blockquote>`);
    } else if (l.trim().startsWith("|")) {
      const tab: string[] = [];
      for (; i < linhas.length && linhas[i].trim().startsWith("|"); i++) tab.push(linhas[i]);
      i--;
      const temCabecalho = tab.length > 1 && RE_SEPARADOR.test(tab[1].trim());
      const linha = (cs: string[], tag: "td" | "th") => `<tr>${cs.map((c) => `<${tag}>${inline(c)}</${tag}>`).join("")}</tr>`;
      const corpo = (temCabecalho ? tab.slice(2) : tab).map((x) => linha(celulas(x), "td")).join("");
      out.push(`<table>${temCabecalho ? `<thead>${linha(celulas(tab[0]), "th")}</thead>` : ""}<tbody>${corpo}</tbody></table>`);
    } else {
      paragrafo.push(l.trim());
    }
  }
  fecharParagrafo();
  fecharPasso();
  fecharListas();
  return out.join("");
}
