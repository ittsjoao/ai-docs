import { textoAjustePrints, textoAjusteComPrints, comMudanca, semMudanca, retNaImagem } from "../ui/editor-print.js";
import assert from "node:assert/strict";

// texto do ajuste: uma linha por passo, em ordem, no formato que a skill entende
assert.equal(textoAjustePrints([
  { passo: 5, tipo: "remover" },
  { passo: 3, tipo: "trocar", imagem: "crops/u001.png" },
]), "Troque a imagem do passo 3 para crops/u001.png.\nRemova a imagem do passo 5.");
assert.equal(textoAjustePrints([]), "");
// print acrescentado num passo que não tinha imagem
assert.equal(textoAjustePrints([
  { passo: 7, tipo: "adicionar", imagem: "crops/u003.png" },
  { passo: 2, tipo: "remover" },
]), "Remova a imagem do passo 2.\nColoque a imagem crops/u003.png no passo 7.");

// "Pedir ajuste" com prints pendentes: o pedido da pessoa e, depois, as linhas dos prints
assert.equal(textoAjusteComPrints("Trocar o título.", [{ passo: 2, tipo: "remover" }]), "Trocar o título.\nRemova a imagem do passo 2.");
assert.equal(textoAjusteComPrints("Trocar o título.", []), "Trocar o título.");

// a mudança mais nova do passo vale; voltar ao print original tira o passo da lista
let l = comMudanca([], { passo: 3, tipo: "trocar", imagem: "crops/u001.png" }, "crops/c004.png");
l = comMudanca(l, { passo: 5, tipo: "remover" }, "shots/002.png");
l = comMudanca(l, { passo: 3, tipo: "trocar", imagem: "crops/u002.png" }, "crops/c004.png");
assert.deepEqual(l, [{ passo: 5, tipo: "remover" }, { passo: 3, tipo: "trocar", imagem: "crops/u002.png" }]);
assert.deepEqual(comMudanca(l, { passo: 3, tipo: "trocar", imagem: "crops/c004.png" }, "crops/c004.png"), [{ passo: 5, tipo: "remover" }]);
assert.deepEqual(semMudanca(l, 5), [{ passo: 3, tipo: "trocar", imagem: "crops/u002.png" }]);

// arraste em pixels da imagem: qualquer direção, preso à imagem, arredondado para fora
assert.deepEqual(retNaImagem({ x: 80.6, y: 40.2 }, { x: 10.4, y: 90.9 }, 100, 100, 4), { x: 10, y: 40, w: 71, h: 51 });
assert.deepEqual(retNaImagem({ x: -20, y: -5 }, { x: 150, y: 30 }, 100, 50, 4), { x: 0, y: 0, w: 100, h: 30 });
assert.equal(retNaImagem({ x: 10, y: 10 }, { x: 12, y: 40 }, 100, 100, 4), null, "arraste curto demais é um clique");
assert.equal(retNaImagem({ x: 120, y: 10 }, { x: 140, y: 40 }, 100, 100, 4), null, "fora da imagem");

console.log("editor-print ok");
