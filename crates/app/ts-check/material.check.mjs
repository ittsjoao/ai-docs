import { htmlMaterial } from "../ui/material.js";
import assert from "node:assert/strict";

const arq = (o) => ({ nome: "a.pdf", tipo: "pdf", bytes: 1, paginas: null, partes: [], texto: null, prints: [], falha: null, ...o });
const det = (material) => ({ id: "s", origem: "material", material });

// sem material.json: a IA ainda não recebeu nada
const preparando = htmlMaterial(det(null));
assert.match(preparando, /<h2 id="reg-titulo">Material enviado<\/h2>/);
assert.match(preparando, /Preparando o material…/);

// dois arquivos e texto digitado: nomes escapados, páginas só no PDF, texto em bloco citado, miniaturas que abrem o print
const cheio = htmlMaterial(det({
  arquivos: [
    arq({ nome: "POP <antigo> & \"NFS-e\".pdf", paginas: 12, prints: ["crops/m001.png", "crops/m002.png"] }),
    arq({ nome: "Anexo prefeitura.docx", tipo: "docx", prints: ["crops/m003.png"] }),
  ],
  texto: "Agora a emissão é pelo portal <nacional>.",
}));
assert.match(cheio, /data-acao="abrir-material" data-nome="POP &#60;antigo&#62; &#38; &#34;NFS-e&#34;\.pdf"/);
assert.match(cheio, /POP &#60;antigo&#62; &#38; &#34;NFS-e&#34;\.pdf/);
assert.doesNotMatch(cheio, /<antigo>|<nacional>/);
assert.match(cheio, /Anexo prefeitura\.docx/);
assert.equal((cheio.match(/12 págs\./g) ?? []).length, 1, "só o PDF tem páginas");
assert.match(cheio, /<blockquote[^>]*>Agora a emissão é pelo portal &#60;nacional&#62;\.<\/blockquote>/);
assert.match(cheio, /Prints tirados dos arquivos/);
for (const rel of ["crops/m001.png", "crops/m002.png", "crops/m003.png"]) assert.match(cheio, new RegExp(`data-print-material="${rel}"`));
assert.match(cheio, /class="print-carregando"/, "a imagem entra depois, pelo carregador");

// PDF de uma página; sem texto nem prints não há bloco de texto nem título dos prints
const um = htmlMaterial(det({ arquivos: [arq({ paginas: 1 })], texto: null }));
assert.match(um, /1 pág\./);
assert.doesNotMatch(um, /blockquote|Prints tirados/);

// arquivo com falha: a frase que o app gravou fica junto do arquivo
const falhou = htmlMaterial(det({ arquivos: [arq({ nome: "ruim.docx", tipo: "docx", falha: "Não deu para ler o texto e os prints deste Word." })], texto: null }));
assert.match(falhou, /<p class="mat-falha">Não deu para ler o texto e os prints deste Word\.<\/p>/);
assert.match(htmlMaterial(det({ arquivos: [arq({ falha: "<b>" })], texto: null })), /mat-falha">&#60;b&#62;</);
assert.doesNotMatch(htmlMaterial(det({ arquivos: [arq()], texto: null })), /mat-falha/);

// edição só com texto e nenhum arquivo
assert.match(htmlMaterial(det({ arquivos: [], texto: "só texto" })), /<blockquote[^>]*>só texto<\/blockquote>/);
assert.match(htmlMaterial(det({ arquivos: [], texto: null })), /Nenhum arquivo ou texto foi enviado\./);

// recolhido: só o botão que reabre e o nome do painel, como o registro
const rec = htmlMaterial(det(null), true);
assert.match(rec, /<button type="button"[^>]*data-acao="registro" aria-expanded="false" aria-label="Abrir material enviado"/);
assert.match(rec, /id="reg-titulo"/);
assert.doesNotMatch(rec, /class="cab"|Preparando/);

// aberto: botão Recolher no cabeçalho
assert.match(cheio, /data-acao="registro" aria-expanded="true" aria-label="Recolher material enviado"/);

console.log("material ok");
