// Prints do rascunho: as figuras do POP, o editor de recorte e tarja e o texto do ajuste com as mudanças.
import type { ApiError, EdicaoPrint, MudancaPrint, RetPrint } from "./tipos.js";
import { urlDoPrint } from "./registro.js";

// ---------- mudanças pendentes ----------

/** Texto do `ajustar` (vai só para a skill, nunca para a tela): uma linha por passo, em ordem. */
export function textoAjustePrints(mudancas: MudancaPrint[]): string {
  return [...mudancas].sort((a, b) => a.passo - b.passo).map((m) => m.tipo === "trocar"
    ? `Troque a imagem do passo ${m.passo} para ${m.imagem}.`
    : `Remova a imagem do passo ${m.passo}.`).join("\n");
}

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

/** Imagens das figuras da sessão aberta, por caminho (`null`: não abriu); trocar de sessão libera. */
let figurasDe = "";
const figuras = new Map<string, Promise<string | null>>();

function imagemDaFigura(id: string, rel: string): Promise<string | null> {
  let p = figuras.get(rel);
  if (!p) {
    p = __TAURI__.core.invoke<ArrayBuffer>("print", { id, rel }).then((b) => urlDoPrint(b, rel), () => null);
    figuras.set(rel, p);
  }
  return p;
}

/** Troca o texto de espera de cada figura (`markdownPop`) pela imagem; o painel redesenha toda hora, então guarda as já abertas. */
export function carregarFiguras(id: string, raiz: HTMLElement): void {
  if (figurasDe !== id) {
    figuras.forEach((p) => p.then((u) => u && URL.revokeObjectURL(u)));
    figuras.clear();
    figurasDe = id;
  }
  raiz.querySelectorAll<HTMLElement>("figure.print-pop[data-print]").forEach(async (fig) => {
    const espera = fig.querySelector(".print-carregando");
    if (!espera) return;
    const url = await imagemDaFigura(id, fig.dataset.print!);
    if (!espera.isConnected || figurasDe !== id) return;
    if (!url) {
      espera.replaceWith(Object.assign(document.createElement("p"), { className: "print-msg", textContent: "Não foi possível abrir este print." }));
      return;
    }
    const img = document.createElement("img");
    img.alt = espera.textContent ?? "";
    img.src = url;
    espera.replaceWith(img);
  });
}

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
  salvando: false,
  fim: null as ((rel: string | null) => void) | null,
};

const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const botao = (nome: string) => el<HTMLDialogElement>("editor").querySelector<HTMLButtonElement>(`[data-editor="${nome}"]`)!;

function atualizarBotoes(): void {
  botao("desfazer").disabled = !ed.rets.length || ed.salvando;
  botao("concluir").disabled = !ed.rets.length || ed.salvando;
  botao("concluir").textContent = ed.salvando ? "Salvando" : "Concluir";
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
  const arraste = ed.inicio && ed.atual ? retNaImagem(ed.inicio, ed.atual, w, h, 1) : null;
  if (ed.pedido?.modo === "recortar") {
    const r = arraste ?? ed.rets[0];
    if (!r) return;
    // o que sai do recorte fica escurecido
    ctx.fillStyle = "rgb(29 42 34 / .62)";
    ctx.beginPath();
    ctx.rect(0, 0, w, h);
    ctx.rect(r.x, r.y, r.w, r.h);
    ctx.fill("evenodd");
    ctx.lineWidth = 2 * linha;
    ctx.strokeStyle = "#fff";
    ctx.strokeRect(r.x, r.y, r.w, r.h);
    return;
  }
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
  Object.assign(ed, { pedido: null, img: null, url: "", rets: [], inicio: null, atual: null, salvando: false });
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
    ? "Arraste sobre a imagem para marcar a parte que fica no POP. Arrastar de novo troca a área."
    : "Arraste sobre cada parte que deve ficar escondida. Pode marcar mais de uma.";
  el("editor-erro").textContent = "";
  const tela = el<HTMLCanvasElement>("editor-tela");
  tela.hidden = true;
  tela.setAttribute("aria-label", `Print do passo ${p.passo}`);
  el("editor-msg").textContent = "Abrindo o print.";
  el("editor-msg").hidden = false;
  Object.assign(ed, { pedido: p, rets: [], inicio: null, atual: null, salvando: false });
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
  tela.addEventListener("pointermove", (e) => {
    if (!ed.inicio) return;
    ed.atual = pontoNaImagem(e);
    desenhar();
  });
  tela.addEventListener("pointerup", (e) => {
    if (!ed.inicio || !ed.img) return;
    const r = retNaImagem(ed.inicio, pontoNaImagem(e), ed.img.naturalWidth, ed.img.naturalHeight, MINIMO_TELA / ed.escala);
    ed.inicio = ed.atual = null;
    if (r) ed.rets = ed.pedido?.modo === "recortar" ? [r] : [...ed.rets, r];
    atualizarBotoes();
    desenhar();
  });
  tela.addEventListener("pointercancel", () => {
    ed.inicio = ed.atual = null;
    desenhar();
  });
  dlg.addEventListener("click", (e) => {
    switch ((e.target as HTMLElement).closest<HTMLElement>("[data-editor]")?.dataset.editor) {
      case "desfazer":
        ed.rets = ed.rets.slice(0, -1);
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
