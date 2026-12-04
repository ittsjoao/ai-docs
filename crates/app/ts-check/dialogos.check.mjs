import { novaGravacao, faltandoNaNova, proximaRodada, marcarRespondida, respostasCompletas, htmlPerguntas } from "../ui/dialogos.js";
import assert from "node:assert/strict";

// nova gravação nos três modos: o que não vale para o modo vai como null
const criar = novaGravacao("criar", { titulo: "  Apuração do ICMS ", alvo: "FIS-33", escopo: "parte", o_que_mudou: "x" });
assert.deepEqual(criar, { titulo: "Apuração do ICMS", tipo: "criar", alvo: null, escopo: "inteiro", o_que_mudou: null });
assert.deepEqual(faltandoNaNova(criar), []);

const inteiro = novaGravacao("editar", { titulo: "Apuração", alvo: " FIS-33 ", escopo: "inteiro", o_que_mudou: "ignorado" });
assert.deepEqual(inteiro, { titulo: "Apuração", tipo: "editar", alvo: "FIS-33", escopo: "inteiro", o_que_mudou: null });

const parte = novaGravacao("editar", { titulo: "Apuração", alvo: "FIS-33", escopo: "parte", o_que_mudou: " Novo campo " });
assert.equal(parte.escopo, "parte");
assert.equal(parte.o_que_mudou, "Novo campo");

// obrigatórios: título sempre; na edição, qual POP; com "só a parte", o que mudou
assert.deepEqual(faltandoNaNova(novaGravacao("criar", { titulo: "  " })), ["titulo"]);
assert.deepEqual(faltandoNaNova(novaGravacao("editar", { titulo: "", alvo: "", escopo: "inteiro" })), ["titulo", "alvo"]);
assert.deepEqual(faltandoNaNova(novaGravacao("editar", { titulo: "a", alvo: "b", escopo: "parte", o_que_mudou: " " })), ["o_que_mudou"]);

// rodadas por sessão: começa em 1, reabrir sem responder não conta, responder ou pular conta
assert.equal(proximaRodada("s1"), 1);
assert.equal(proximaRodada("s1"), 1, "reabrir depois de Cancelar");
marcarRespondida("s1");
assert.equal(proximaRodada("s1"), 2);
assert.equal(proximaRodada("s2"), 1, "cada sessão conta a sua");
marcarRespondida("s1");
assert.equal(proximaRodada("s1"), 3);

// resposta: opção marcada ou texto livre
assert.ok(respostasCompletas([{ id: "a", escolhas: ["x"], outro: null }, { id: "b", escolhas: [], outro: "livre" }]));
assert.ok(!respostasCompletas([{ id: "a", escolhas: [], outro: null }]));

// rádio ou caixa conforme `multipla`, sempre com "Outra resposta", texto escapado
const html = htmlPerguntas({ perguntas: [
  { id: "dep", pergunta: "Qual departamento?", opcoes: ["Fiscal", "Pessoal"], multipla: false },
  { id: "sis", pergunta: "Quais sistemas <b>?", opcoes: ["Domínio"], multipla: true },
] });
assert.equal((html.match(/type="radio" name="dep"/g) ?? []).length, 2);
assert.equal((html.match(/type="checkbox" name="sis"/g) ?? []).length, 1);
assert.equal((html.match(/Outra resposta/g) ?? []).length, 2);
assert.match(html, /name="dep__outro"/);
assert.doesNotMatch(html, /<b>/);

console.log("diálogos ok");
