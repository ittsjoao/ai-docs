import { novaGravacao, faltandoNaNova, novoMaterial, faltandoNoMaterial, htmlEnvios, recusaDoArquivo, proximaRodada, marcarRespondida, respostasCompletas, htmlPerguntas, htmlGaleria, avisoPrintsNoAjuste } from "../ui/dialogos.js";
import assert from "node:assert/strict";

// nova gravação nos três modos: o que não vale para o modo vai como null
const criar = novaGravacao("criar", { titulo: "  Apuração do ICMS ", alvo: "FIS-33", escopo: "parte", o_que_mudou: "x" });
assert.deepEqual(criar, { titulo: "Apuração do ICMS", tipo: "criar", alvo: null, alvo_id: null, escopo: "inteiro", o_que_mudou: null });
assert.deepEqual(faltandoNaNova(criar), []);

const inteiro = novaGravacao("editar", { titulo: "Apuração", alvo: " FIS-33 ", escopo: "inteiro", o_que_mudou: "ignorado" });
assert.deepEqual(inteiro, { titulo: "Apuração", tipo: "editar", alvo: "FIS-33", alvo_id: null, escopo: "inteiro", o_que_mudou: null });
// o POP escolhido na lista leva o id do documento; criar nunca leva
assert.equal(novaGravacao("editar", { titulo: "a", alvo: "FIS-25 · DASN-Mei", alvo_id: "doc-25" }).alvo_id, "doc-25");
assert.equal(novaGravacao("criar", { titulo: "a", alvo_id: "doc-25" }).alvo_id, null);

const parte = novaGravacao("editar", { titulo: "Apuração", alvo: "FIS-33", escopo: "parte", o_que_mudou: " Novo campo " });
assert.equal(parte.escopo, "parte");
assert.equal(parte.o_que_mudou, "Novo campo");

// obrigatórios: título sempre; na edição, qual POP; com "só a parte", o que mudou
assert.deepEqual(faltandoNaNova(novaGravacao("criar", { titulo: "  " })), ["titulo"]);
assert.deepEqual(faltandoNaNova(novaGravacao("editar", { titulo: "", alvo: "", escopo: "inteiro" })), ["titulo", "alvo"]);
assert.deepEqual(faltandoNaNova(novaGravacao("editar", { titulo: "a", alvo: "b", escopo: "parte", o_que_mudou: " " })), ["o_que_mudou"]);
// com a lista dos POPs, texto digitado sem escolher não basta; sem lista (falhou), o texto livre vale
const digitado = novaGravacao("editar", { titulo: "a", alvo: "dasn" });
assert.deepEqual(faltandoNaNova(digitado, true), ["alvo"]);
assert.deepEqual(faltandoNaNova(digitado, false), []);
assert.deepEqual(faltandoNaNova(novaGravacao("editar", { titulo: "a", alvo: "FIS-25 · DASN-Mei", alvo_id: "doc-25" }), true), []);
assert.deepEqual(faltandoNaNova(novaGravacao("criar", { titulo: "a" }), true), [], "criar não tem lista");

// POP a partir de material: texto em branco vai como null; criar não leva alvo
assert.deepEqual(novoMaterial("criar", { titulo: " X ", texto: "  " }), { titulo: "X", tipo: "criar", alvo: null, alvo_id: null, texto: null });
assert.deepEqual(novoMaterial("criar", { titulo: "X", alvo: "FIS-25", alvo_id: "doc-25", texto: " passo 1 " }), { titulo: "X", tipo: "criar", alvo: null, alvo_id: null, texto: "passo 1" });
assert.deepEqual(novoMaterial("editar", { titulo: "a", alvo: " FIS-25 · DASN-Mei ", alvo_id: "doc-25", texto: " prazo de 10 dias " }),
  { titulo: "a", tipo: "editar", alvo: "FIS-25 · DASN-Mei", alvo_id: "doc-25", texto: "prazo de 10 dias" });

// criar precisa de um arquivo ou de um texto; envio com erro não conta, envio ainda subindo conta
const semNada = novoMaterial("criar", { titulo: "X" });
assert.deepEqual(faltandoNoMaterial(semNada, []), ["material"]);
assert.deepEqual(faltandoNoMaterial(semNada, [{ chave: "1", nome: "a.xlsx", erro: "Envie PDF, Word (.docx) ou texto (.txt, .md)." }]), ["material"]);
assert.deepEqual(faltandoNoMaterial(semNada, [{ chave: "1", nome: "a.pdf", envio: "e1" }]), []);
assert.deepEqual(faltandoNoMaterial(semNada, [{ chave: "1", nome: "a.pdf" }]), [], "subindo ainda");
assert.deepEqual(faltandoNoMaterial(novoMaterial("criar", { titulo: "X", texto: "passo 1" }), []), []);
assert.deepEqual(faltandoNoMaterial(novoMaterial("criar", { titulo: " " }), []), ["titulo", "material"]);
// editar: o POP e o que muda; o arquivo é opcional
assert.deepEqual(faltandoNoMaterial(novoMaterial("editar", { titulo: "a", alvo: "FIS-25" }), []), ["texto"]);
assert.deepEqual(faltandoNoMaterial(novoMaterial("editar", { titulo: "a", alvo: "", texto: "x" }), []), ["alvo"]);
assert.deepEqual(faltandoNoMaterial(novoMaterial("editar", { titulo: "a", alvo: "dasn", texto: "x" }), [], true), ["alvo"]);
assert.deepEqual(faltandoNoMaterial(novoMaterial("editar", { titulo: "a", alvo: "FIS-25", alvo_id: "doc-25", texto: "x" }), [], true), []);

// lista dos envios: nome escapado, "Enviando…" enquanto sobe, erro como alerta, Remover com o nome
const envios = htmlEnvios([
  { chave: "1", nome: "<b>.pdf" },
  { chave: "2", nome: "ok.docx", envio: "e2" },
  { chave: "3", nome: "velho.doc", erro: "Este Word é do formato antigo. Salve como .docx ou PDF e envie de novo." },
]);
assert.match(envios, /&#60;b&#62;\.pdf/);
assert.doesNotMatch(envios, /<b>/);
assert.equal((envios.match(/Enviando…/g) ?? []).length, 1);
assert.match(envios, /role="alert"[^>]*>Este Word é do formato antigo/);
assert.equal((envios.match(/role="alert"/g) ?? []).length, 1);
assert.equal((envios.match(/data-remover="/g) ?? []).length, 3);
assert.match(envios, /aria-label="Remover ok\.docx"/);
assert.match(envios, /aria-label="Remover &#60;b&#62;\.pdf"/);
assert.equal(htmlEnvios([]), "");

// recusa antes de subir, com as frases do serviço; a extensão não liga para a caixa
assert.equal(recusaDoArquivo("POP.PDF", 1), null);
assert.equal(recusaDoArquivo("notas.md", 1), null);
assert.equal(recusaDoArquivo("Passo.docx", 50 * 1024 * 1024), null, "50 MB cabe");
assert.equal(recusaDoArquivo("velho.DOC", 1), "Este Word é do formato antigo. Salve como .docx ou PDF e envie de novo.");
assert.equal(recusaDoArquivo("planilha.xlsx", 1), "Envie PDF, Word (.docx) ou texto (.txt, .md).");
assert.equal(recusaDoArquivo("semextensao", 1), "Envie PDF, Word (.docx) ou texto (.txt, .md).");
assert.equal(recusaDoArquivo("grande.pdf", 50 * 1024 * 1024 + 1), "Este arquivo passa de 50 MB.");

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

// pergunta de prints: um grupo de rádios por passo, a primeira opção marcada, "Sem print" em todo passo
const prints = htmlPerguntas({ perguntas: [{
  id: "prints", tipo: "prints", pergunta: "Escolha o print de cada passo", opcoes: [], multipla: false,
  passos: [
    { n: 3, texto: "Clicar em **Gravar**", opcoes: ["crops/c004.png", "shots/00031200.png"] },
    { n: 5, texto: "Salvar <já>", opcoes: ["crops/c007.png"] },
  ],
}] });
assert.equal((prints.match(/type="radio" name="prints__p3"/g) ?? []).length, 3);
assert.equal((prints.match(/type="radio" name="prints__p5"/g) ?? []).length, 2);
assert.equal((prints.match(/Sem print/g) ?? []).length, 2);
assert.match(prints, /name="prints__p3" value="crops\/c004.png" checked/);
assert.match(prints, /name="prints__p3" value="" *>/, "Sem print sem marcar");
assert.match(prints, /name="prints__p5" value="" *>/);
assert.match(prints, /<img data-rel="crops\/c004.png" alt="Clicar em Gravar">/, "miniatura com o texto do passo");
assert.match(prints, /data-ampliar="shots\/00031200.png"/);
assert.match(prints, /Recorte do clique/);
assert.match(prints, /Tela inteira/);
assert.match(prints, /Clicar em <b>Gravar<\/b>/);
assert.doesNotMatch(prints, /<já>/);
assert.doesNotMatch(prints, /Outra resposta/);
assert.ok(respostasCompletas([{ id: "prints", escolhas: [], outro: null, prints: [{ n: 3, imagem: null }] }]));

// galeria do Trocar: um rádio por print, o atual marcado; o nome diz o tipo (cópia editada à parte)
const galeria = htmlGaleria(["crops/c001.png", "crops/u001.png", "shots/001.png", "shots/002.png"], "shots/002.png");
assert.equal((galeria.match(/type="radio"/g) ?? []).length, 4);
assert.match(galeria, /value="shots\/002\.png" checked><span>Tela inteira 2 · atual<\/span>/);
assert.match(galeria, /<span>Cópia editada<\/span>/);
assert.equal((galeria.match(/ checked/g) ?? []).length, 1);

// pedir ajuste com prints pendentes: frase simples, sem caminhos
assert.equal(avisoPrintsNoAjuste(0), "");
assert.equal(avisoPrintsNoAjuste(1), "O print que você mudou vai junto com este pedido.");
assert.equal(avisoPrintsNoAjuste(3), "Os 3 prints que você mudou vão junto com este pedido.");

console.log("diálogos ok");
