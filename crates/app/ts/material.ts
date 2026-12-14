// Coluna da direita de um POP que veio de arquivo ou texto: o que foi enviado e os prints tirados dos arquivos.
import type { ArquivoMaterial, Detalhe } from "./tipos.js";
import { esc } from "./texto.js";
import { icone } from "./icones.js";
import { imagemDaFigura } from "./editor-print.js";

const paginas = (a: ArquivoMaterial) => a.paginas === null ? "" : `<small>${a.paginas} ${a.paginas === 1 ? "pág." : "págs."}</small>`;

function arquivo(a: ArquivoMaterial): string {
  const falha = a.falha ? `<p class="mat-falha">Não deu para tirar os prints deste arquivo.</p>` : "";
  return `<li><button type="button" class="mat-arq" data-acao="abrir-material" data-nome="${esc(a.nome)}" title="Abrir no programa do Windows">`
    + `<span class="mat-nome">${esc(a.nome)}</span>${paginas(a)}</button>${falha}</li>`;
}

/** Miniatura que abre o print; a imagem entra depois (`carregarMiniaturas`). */
function miniatura(rel: string, nome: string, n: number): string {
  return `<li><button type="button" class="miniatura" data-print-material="${esc(rel)}" data-nome="${esc(nome)}" aria-label="Ver o print ${n} de ${esc(nome)}">`
    + `<span class="print-carregando">${n}</span></button></li>`;
}

/** Recolhido, vira a mesma faixa estreita do registro. */
export function htmlMaterial(d: Detalhe | null, recolhido = false): string {
  if (recolhido) {
    return `<button type="button" class="btn sec icone" data-acao="registro" aria-expanded="false" aria-label="Abrir material enviado" title="Abrir material enviado">${icone("panel-right-open")}</button>
      <h2 id="reg-titulo" class="reg-vertical">Material enviado</h2>`;
  }
  const topo = `<header class="cab"><div class="cab-topo"><h2 id="reg-titulo">Material enviado</h2>
    <button type="button" class="btn sec icone" data-acao="registro" aria-expanded="true" aria-label="Recolher material enviado" title="Recolher material enviado">${icone("panel-right-close")}</button></div></header>`;
  const m = d?.material;
  if (!m) return `${topo}<p class="reg-vazio">Preparando o material…</p>`;
  if (!m.arquivos.length && !m.texto) return `${topo}<p class="reg-vazio">Nenhum arquivo ou texto foi enviado.</p>`;

  const arquivos = m.arquivos.length ? `<ul class="mat-arqs">${m.arquivos.map(arquivo).join("")}</ul>` : "";
  const texto = m.texto ? `<blockquote class="mat-texto">${esc(m.texto)}</blockquote>` : "";
  const prints = m.arquivos.flatMap((a) => a.prints.map((rel) => [rel, a.nome] as const));
  const miniaturas = prints.length
    ? `<h3 class="mat-sub">Prints tirados dos arquivos</h3><ul class="mat-prints">${prints.map(([rel, nome], i) => miniatura(rel, nome, i + 1)).join("")}</ul>`
    : "";
  return `${topo}<div class="mat">${arquivos}${texto}${miniaturas}</div>`;
}

/** Troca o número de espera de cada miniatura pela imagem do print. */
export function carregarMiniaturas(id: string, raiz: HTMLElement): void {
  raiz.querySelectorAll<HTMLElement>("[data-print-material]").forEach(async (b) => {
    const espera = b.querySelector(".print-carregando");
    if (!espera) return;
    const url = await imagemDaFigura(id, b.dataset.printMaterial!);
    if (!espera.isConnected) return;
    if (!url) { espera.textContent = "Sem imagem"; return; }
    const img = document.createElement("img");
    img.alt = "";
    img.src = url;
    espera.replaceWith(img);
  });
}
