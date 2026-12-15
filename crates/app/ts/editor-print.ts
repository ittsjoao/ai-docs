// Prints do rascunho: as figuras do POP, o editor de recorte e tarja e o texto do ajuste com as mudanças.
import type { ApiError, EdicaoPrint, MudancaPrint, RetPrint } from "./tipos.js";
import { urlDoPrint } from "./registro.js";

// ---------- mudanças pendentes ----------

/** Texto do `ajustar` (vai só para a skill, nunca para a tela): uma linha por passo, em ordem. */
export function textoAjustePrints(mudancas: MudancaPrint[]): string {
  const linha = (m: MudancaPrint) => {
    switch (m.tipo) {
      case "trocar": return `Troque a imagem do passo ${m.passo} para ${m.imagem}.`;
      case "adicionar": return `Coloque a imagem ${m.imagem} no passo ${m.passo}.`;
      case "remover": return `Remova a imagem do passo ${m.passo}.`;
    }
  };
  return [...mudancas].sort((a, b) => a.passo - b.passo).map(linha).join("\n");
}

/** Pedido de ajuste escrito pela pessoa com as linhas dos prints pendentes no fim. */
export const textoAjusteComPrints = (texto: string, mudancas: MudancaPrint[]) =>
  mudancas.length ? `${texto}\n${textoAjustePrints(mudancas)}` : texto;

/** Lista sem o passo `passo`. */
export const semMudanca = (lista: MudancaPrint[], passo: number) => lista.filter((m) => m.passo !== passo);

/** A mudança mais nova do passo vale; trocar de volta para o print do texto (`original`) tira o passo da lista. */
export function comMudanca(lista: MudancaPrint[], m: MudancaPrint, original: string): MudancaPrint[] {
  const resto = semMudanca(lista, m.passo);
  return m.tipo === "trocar" && m.imagem === original ? resto : [...resto, m];
}

export interface Ponto { x: number; y: number; }

/**
 * Retângulo entre dois pontos do arraste, em pixels da imagem: qualquer direção, preso à imagem e
 * arredondado para fora. `null` se ficou menor que `minimo` (foi um clique).
 */
export function retNaImagem(a: Ponto, b: Ponto, largura: number, altura: number, minimo: number): RetPrint | null {
  const preso = (v: number, max: number) => Math.min(Math.max(v, 0), max);
  const x0 = Math.floor(preso(Math.min(a.x, b.x), largura)), x1 = Math.ceil(preso(Math.max(a.x, b.x), largura));
  const y0 = Math.floor(preso(Math.min(a.y, b.y), altura)), y1 = Math.ceil(preso(Math.max(a.y, b.y), altura));
  return x1 - x0 < minimo || y1 - y0 < minimo ? null : { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}

// ---------- figuras do POP ----------

/** Imagens das figuras da sessão aberta, por caminho; trocar de sessão libera. */
let figurasDe = "";
const figuras = new Map<string, Promise<string | null>>();

function imagemDaFigura(id: string, rel: string): Promise<string | null> {
  const guardada = figuras.get(rel);
  if (guardada) return guardada;
  const p: Promise<string | null> = __TAURI__.core.invoke<ArrayBuffer>("print", { id, rel }).then((b) => urlDoPrint(b, rel), () => {
    // a falha não fica guardada: o próximo desenho tenta de novo
    if (figuras.get(rel) === p) figuras.delete(rel);
    return null;
  });
  figuras.set(rel, p);
  return p;
}

/** Onde ficam as imagens a carregar e o que fazer sem a imagem. */
export interface Imagens {
  seletor: string;
  /** Caminho do print (`crops/…` ou `shots/…`) no elemento. */
  rel: (el: HTMLElement) => string;
  semImagem: (espera: Element) => void;
  /** Texto alternativo; sem ele, o texto de espera. */
  alt?: string;
}

/**
 * Troca o texto de espera (`.print-carregando`) de cada elemento pela imagem do print; o painel
 * redesenha toda hora, então guarda as já abertas. Trocar de sessão libera.
 */
export function carregarImagens(id: string, raiz: HTMLElement, o: Imagens): void {
  if (figurasDe !== id) {
    figuras.forEach((p) => p.then((u) => u && URL.revokeObjectURL(u)));
    figuras.clear();
    figurasDe = id;
  }
  raiz.querySelectorAll<HTMLElement>(o.seletor).forEach(async (el) => {
    const espera = el.querySelector(".print-carregando");
    if (!espera) return;
    const url = await imagemDaFigura(id, o.rel(el));
    if (!espera.isConnected || figurasDe !== id) return;
    if (!url) return o.semImagem(espera);
    const img = document.createElement("img");
    img.alt = o.alt ?? espera.textContent ?? "";
    img.src = url;
    espera.replaceWith(img);
  });
}

/** As figuras do POP (`markdownPop`). */
export const carregarFiguras = (id: string, raiz: HTMLElement) => carregarImagens(id, raiz, {
  seletor: "figure.print-pop[data-print]",
  rel: (fig) => fig.dataset.print!,
  semImagem: (espera) => espera.replaceWith(Object.assign(document.createElement("p"), { className: "print-msg", textContent: "Não consegui abrir esse print." })),
});

// ---------- editor ----------

export type ModoEditor = "recortar" | "tarjar";
export interface PedidoEditor { id: string; rel: string; passo: number; modo: ModoEditor; }

/** Arraste menor que isto (em px da tela) é um clique, não uma área. */
const MINIMO_TELA = 6;

const ed = {
  pedido: null as PedidoEditor | null,
  img: null as HTMLImageElement | null,
  url: "",
  /** px da tela por px da imagem */
  escala: 1,
  rets: [] as RetPrint[],
  inicio: null as Ponto | null,
  atual: null as Ponto | null,
  /** Primeiro canto marcado com um clique (alternativa ao arraste); o próximo clique fecha a área. */
  ancora: null as Ponto | null,
  salvando: false,
  fim: null as ((rel: string | null) => void) | null,
};

const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const botao = (nome: string) => el<HTMLDialogElement>("editor").querySelector<HTMLButtonElement>(`[data-editor="${nome}"]`)!;

function atualizarBotoes(): void {
  botao("desfazer").disabled = !ed.rets.length || ed.salvando;
  botao("concluir").disabled = !ed.rets.length || ed.salvando;
  botao("cancelar").disabled = ed.salvando;
  botao("concluir").textContent = ed.salvando ? "Salvando" : "Concluir";
}

/** O primeiro canto do clique-clique: uma cruz branca com contorno verde até o segundo clique. */
function cruz(ctx: CanvasRenderingContext2D, p: Ponto, linha: number): void {
  const t = 8 * linha;
  for (const [cor, largura] of [["#fff", 4], ["#23443a", 2]] as const) {
    ctx.strokeStyle = cor;
    ctx.lineWidth = largura * linha;
    ctx.beginPath();
    ctx.moveTo(p.x - t, p.y);
    ctx.lineTo(p.x + t, p.y);
    ctx.moveTo(p.x, p.y - t);
    ctx.lineTo(p.x, p.y + t);
    ctx.stroke();
  }
}

function desenhar(): void {
  const tela = el<HTMLCanvasElement>("editor-tela");
  const img = ed.img;
  const ctx = tela.getContext("2d");
  if (!img || !ctx) return;
  const w = img.naturalWidth, h = img.naturalHeight;
  // desenha em px da imagem; a transformação leva para a tela (com a densidade do monitor)
  const k = ed.escala * devicePixelRatio;
  ctx.setTransform(k, 0, 0, k, 0, 0);
  ctx.drawImage(img, 0, 0);
  const linha = 1 / ed.escala; // 1 px da tela
  // a área em andamento sai do arraste ou do primeiro canto do clique-clique até o ponteiro
  const de = ed.inicio ?? ed.ancora;
  const arraste = de && ed.atual ? retNaImagem(de, ed.atual, w, h, 1) : null;
  if (ed.pedido?.modo === "recortar") {
    const r = arraste ?? ed.rets[0];
    if (r) {
      // o que sai do recorte fica escurecido
      ctx.fillStyle = "rgb(29 42 34 / .62)";
      ctx.beginPath();
      ctx.rect(0, 0, w, h);
      ctx.rect(r.x, r.y, r.w, r.h);
      ctx.fill("evenodd");
      ctx.lineWidth = 2 * linha;
      ctx.strokeStyle = "#fff";
      ctx.strokeRect(r.x, r.y, r.w, r.h);
    }
  } else {
    ctx.fillStyle = "#000";
    for (const r of ed.rets) ctx.fillRect(r.x, r.y, r.w, r.h);
    if (arraste) {
      ctx.fillStyle = "rgb(0 0 0 / .7)";
      ctx.fillRect(arraste.x, arraste.y, arraste.w, arraste.h);
      ctx.lineWidth = 2 * linha;
      ctx.strokeStyle = "#fff";
      ctx.setLineDash([4 * linha, 3 * linha]);
      ctx.strokeRect(arraste.x, arraste.y, arraste.w, arraste.h);
      ctx.setLineDash([]);
    }
  }
  if (ed.ancora && !arraste) cruz(ctx, ed.ancora, linha);
}

/** Ajusta o canvas para a imagem caber no diálogo. */
function dimensionar(): void {
  const img = ed.img!;
  const tela = el<HTMLCanvasElement>("editor-tela");
  const largura = Math.min(1100, innerWidth - 32) - 46;
  const altura = innerHeight - 250;
  ed.escala = Math.min(1, largura / img.naturalWidth, Math.max(altura, 160) / img.naturalHeight);
  const cw = img.naturalWidth * ed.escala, ch = img.naturalHeight * ed.escala;
  tela.style.width = `${cw}px`;
  tela.style.height = `${ch}px`;
  tela.width = Math.round(cw * devicePixelRatio);
  tela.height = Math.round(ch * devicePixelRatio);
}

function pontoNaImagem(e: PointerEvent): Ponto {
  const r = el<HTMLCanvasElement>("editor-tela").getBoundingClientRect();
  return { x: (e.clientX - r.left) / ed.escala, y: (e.clientY - r.top) / ed.escala };
}

function terminar(rel: string | null): void {
  const fim = ed.fim;
  ed.fim = null;
  const dlg = el<HTMLDialogElement>("editor");
  if (dlg.open) dlg.close();
  if (ed.url) URL.revokeObjectURL(ed.url);
  Object.assign(ed, { pedido: null, img: null, url: "", rets: [], inicio: null, atual: null, ancora: null, salvando: false });
  fim?.(rel);
}

async function concluir(): Promise<void> {
  const p = ed.pedido;
  if (!p || !ed.rets.length || ed.salvando) return;
  const edicao: EdicaoPrint = p.modo === "recortar" ? { tipo: "recortar", ...ed.rets[0] } : { tipo: "tarjar", retangulos: ed.rets };
  ed.salvando = true;
  el("editor-erro").textContent = "";
  atualizarBotoes();
  try {
    const rel = await __TAURI__.core.invoke<string>("editar_print", { id: p.id, origem: p.rel, edicao });
    if (ed.pedido === p) terminar(rel);
  } catch (e) {
    if (ed.pedido !== p) return;
    ed.salvando = false;
    el("editor-erro").textContent = (e as ApiError)?.mensagem ?? "Não consegui salvar a cópia do print.";
    atualizarBotoes();
    botao("concluir").focus(); // ficou desabilitado durante o salvamento e o foco se perdeu
  }
}

/**
 * Abre o print no editor. Devolve o caminho da cópia nova (`crops/u###.png`) quando a pessoa
 * conclui, ou `null` se cancelou.
 */
export function abrirEditor(p: PedidoEditor): Promise<string | null> {
  if (ed.fim) terminar(null);
  const dlg = el<HTMLDialogElement>("editor");
  const recortar = p.modo === "recortar";
  el("editor-titulo").textContent = `${recortar ? "Recortar" : "Tarjar"} o print do passo ${p.passo}`;
  el("editor-dica").textContent = recortar
    ? "Arraste sobre a imagem, ou clique em dois cantos opostos, para marcar a parte que fica no POP. Marcar de novo troca a área."
    : "Arraste sobre cada parte que deve ficar escondida, ou clique em dois cantos opostos dela. Pode marcar mais de uma.";
  el("editor-erro").textContent = "";
  const tela = el<HTMLCanvasElement>("editor-tela");
  tela.hidden = true;
  tela.setAttribute("aria-label", `Print do passo ${p.passo}`);
  el("editor-msg").textContent = "Abrindo o print.";
  el("editor-msg").hidden = false;
  Object.assign(ed, { pedido: p, rets: [], inicio: null, atual: null, ancora: null, salvando: false });
  atualizarBotoes();
  dlg.showModal();
  botao("cancelar").focus();

  void (async () => {
    try {
      const bytes = await __TAURI__.core.invoke<ArrayBuffer>("print", { id: p.id, rel: p.rel });
      if (ed.pedido !== p) return;
      ed.url = urlDoPrint(bytes, p.rel);
      const img = new Image();
      img.src = ed.url;
      await img.decode();
      if (ed.pedido !== p) return;
      ed.img = img;
      dimensionar();
      tela.hidden = false;
      el("editor-msg").hidden = true;
      desenhar();
    } catch {
      if (ed.pedido === p) el("editor-msg").textContent = "Não consegui abrir esse print.";
    }
  })();
  return new Promise((ok) => { ed.fim = ok; });
}

/** Liga o arraste e os botões do editor; chamar uma vez. */
export function ligarEditor(): void {
  const dlg = el<HTMLDialogElement>("editor");
  const tela = el<HTMLCanvasElement>("editor-tela");
  tela.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || !ed.img || ed.salvando) return;
    tela.setPointerCapture(e.pointerId);
    ed.inicio = ed.atual = pontoNaImagem(e);
  });
  // com o primeiro canto marcado, a área acompanha o ponteiro até o segundo clique
  tela.addEventListener("pointermove", (e) => {
    if (!ed.inicio && !ed.ancora) return;
    ed.atual = pontoNaImagem(e);
    desenhar();
  });
  tela.addEventListener("pointerup", (e) => {
    if (!ed.inicio || !ed.img) return;
    const w = ed.img.naturalWidth, h = ed.img.naturalHeight, minimo = MINIMO_TELA / ed.escala;
    const p = pontoNaImagem(e);
    let r = retNaImagem(ed.inicio, p, w, h, minimo);
    ed.inicio = ed.atual = null;
    // sem arraste: o primeiro clique marca um canto e o segundo fecha a área (alternativa ao arraste)
    if (r) ed.ancora = null;
    else if (!ed.ancora) ed.ancora = p;
    else {
      r = retNaImagem(ed.ancora, p, w, h, minimo);
      ed.ancora = null;
    }
    if (r) ed.rets = ed.pedido?.modo === "recortar" ? [r] : [...ed.rets, r];
    atualizarBotoes();
    desenhar();
  });
  tela.addEventListener("pointercancel", () => {
    ed.inicio = ed.atual = ed.ancora = null;
    desenhar();
  });
  dlg.addEventListener("click", (e) => {
    switch ((e.target as HTMLElement).closest<HTMLElement>("[data-editor]")?.dataset.editor) {
      case "desfazer":
        ed.rets = ed.rets.slice(0, -1);
        ed.ancora = null;
        atualizarBotoes();
        desenhar();
        // o botão fica desabilitado sem áreas: o foco não se perde
        if (!ed.rets.length) botao("cancelar").focus();
        return;
      case "cancelar": return terminar(null);
      case "concluir": return void concluir();
    }
  });
  // Esc cancela, menos no meio do salvamento (a cópia já está sendo gravada)
  dlg.addEventListener("cancel", (e) => {
    e.preventDefault();
    if (!ed.salvando) terminar(null);
  });
  // o navegador pode fechar mesmo com o Esc recusado (segundo Esc seguido): conta como Cancelar
  dlg.addEventListener("close", () => { if (ed.fim) terminar(null); });
}
