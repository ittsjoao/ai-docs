import { filtrarPops, htmlOpcoesPops, popPeloTexto, rotuloPopWiki, textoDaLista } from "../ui/lista-pops.js";
import { normalizar } from "../ui/texto.js";
import assert from "node:assert/strict";

const pop = (codigo, nome, departamento) => ({ id: `doc-${codigo}`, codigo, nome, departamento, url: null });
const pops = [
  pop("FIS-25", "DASN-Mei", "Fiscal"),
  pop("PES-19", "Admissão de Funcionário", "Pessoal"),
  pop("PES-11", "DCTFWeb", "Fiscal"),
  pop("TI-01", "Sincronizar usuários do AD", "TI-Operacional"),
];

assert.equal(normalizar("Admissão ÇÃO"), "admissao cao");
assert.equal(rotuloPopWiki(pops[0]), "FIS-25 · DASN-Mei");

// busca sem acento e sem caixa, por código, nome ou departamento; todas as palavras contam
const cods = (busca) => filtrarPops(pops, busca).map((p) => p.codigo);
assert.deepEqual(cods(""), ["FIS-25", "PES-19", "PES-11", "TI-01"]);
assert.deepEqual(cods("  "), ["FIS-25", "PES-19", "PES-11", "TI-01"]);
assert.deepEqual(cods("admissao"), ["PES-19"]);
assert.deepEqual(cods("ADMISSÃO"), ["PES-19"]);
assert.deepEqual(cods("fis-25"), ["FIS-25"]);
assert.deepEqual(cods("fiscal"), ["FIS-25", "PES-11"], "departamento");
assert.deepEqual(cods("fiscal dctf"), ["PES-11"]);
assert.deepEqual(cods("usuarios"), ["TI-01"]);
assert.deepEqual(cods("xyz"), []);
// o rótulo inteiro (com o ·) acha o próprio POP: o campo depois de escolher mostra o rótulo
for (const p of pops) assert.ok(filtrarPops(pops, rotuloPopWiki(p)).includes(p), rotuloPopWiki(p));
assert.deepEqual(cods("·"), ["FIS-25", "PES-19", "PES-11", "TI-01"]);

// texto que já nomeia um POP (sessão antiga sem id, código digitado) ganha o id; ambíguo não
const repetido = [...pops, pop("PES-11", "DCTFWeb", "Pessoal")];
repetido[4].id = "doc-PES-11-p";
assert.equal(popPeloTexto(pops, " FIS-25 · DASN-Mei ")?.id, "doc-FIS-25");
assert.equal(popPeloTexto(pops, "fis-25")?.id, "doc-FIS-25");
assert.equal(popPeloTexto(repetido, "PES-11"), null);
assert.equal(popPeloTexto(pops, "DASN"), null);
assert.equal(popPeloTexto(pops, "  "), null);

// opções: código em destaque, departamento à parte, escolhido marcado, ativo com id para o aria-activedescendant
const html = htmlOpcoesPops([pops[0], pop("X-1", "<b>", "Dep & cia")], 1, "doc-FIS-25");
assert.equal((html.match(/role="option"/g) ?? []).length, 3, "dois POPs e o Não está na lista");
assert.match(html, /id="nova-pop-2" role="option" data-livre aria-selected="false" class="pop-livre">Não está na lista/);
assert.match(htmlOpcoesPops([pops[0]], 1, null), /class="pop-livre ativo"/, "o Não está na lista anda pelas setas");
assert.match(html, /id="nova-pop-0" role="option" data-i="0" aria-selected="true">/);
assert.match(html, /id="nova-pop-1" role="option" data-i="1" aria-selected="false" class="ativo">/);
assert.match(html, /<span class="cod">FIS-25<\/span> · DASN-Mei/);
assert.match(html, /<span class="pop-op-dep">Fiscal<\/span>/);
assert.doesNotMatch(html, /<b>/);
const vazia = htmlOpcoesPops([], -1, null);
assert.match(vazia, /Nenhum POP encontrado/);
assert.match(vazia, /id="nova-pop-0" role="option" data-livre/, "lista vazia ainda deixa escrever");

// texto embaixo do campo
const iso = "2026-12-07T13:05:00Z";
const d = new Date(iso);
const p2 = (n) => String(n).padStart(2, "0");
const de = `${p2(d.getDate())}/${p2(d.getMonth() + 1)} às ${p2(d.getHours())}:${p2(d.getMinutes())}`;
assert.equal(textoDaLista({ carregando: true, falhou: false, temLista: false, atualizado: null }), "Carregando os POPs da wiki…");
assert.equal(textoDaLista({ carregando: true, falhou: false, temLista: true, atualizado: iso }), "Atualizando a lista…");
assert.equal(textoDaLista({ carregando: false, falhou: false, temLista: true, atualizado: iso }), `Lista de ${de}`);
assert.equal(textoDaLista({ carregando: false, falhou: true, temLista: false, atualizado: null }), "Não consegui buscar os POPs da wiki agora. Escreva o nome ou o código do POP.");
assert.equal(textoDaLista({ carregando: false, falhou: true, temLista: true, atualizado: iso }), `Não consegui atualizar a lista agora. Lista de ${de}.`);

assert.equal(textoDaLista({ carregando: false, falhou: false, temLista: true, atualizado: iso, livre: true }), "Escreva o nome ou o código do POP como está na wiki.");

console.log("lista de POPs ok");
