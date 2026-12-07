import { markdownPop, camposPop } from "../ui/markdown.js";
import assert from "node:assert/strict";

const pop = `> Apurar o imposto do mês e enviar a guia para o cliente.

| Campo | Valor |
|---|---|
| Código | FIS-33 |
| Cargo responsável | Assistente |
| Periodicidade | Mensal |

---

## DESCRIÇÃO

1. Clicar em **Movimentos > Apuração**.
2. Conferir a compensação.
    - a. Se houver: x
    - b. Se não houver: seguir para o passo 3.
3. Fim do processo.

## LINK TUTORIAL

- [Tutorial Domínio](https://x)
`;
const html = markdownPop(pop);

// tabela de campos: <table> de 2 colunas, cabeçalho separado das linhas
assert.match(html, /<table>/);
const linhas = [...html.matchAll(/<tr>(.*?)<\/tr>/g)].map((m) => m[1]);
assert.equal(linhas.length, 4, "cabeçalho + 3 campos");
for (const l of linhas) assert.equal((l.match(/<t[dh]>/g) ?? []).length, 2, `2 colunas: ${l}`);
assert.match(html, /<td>Cargo responsável<\/td><td>Assistente<\/td>/);
assert.doesNotMatch(html, /---/, "linha separadora da tabela e o --- não aparecem como texto");
assert.match(html, /<hr>/);

// citação, título de seção, negrito com > escapado
assert.match(html, /<blockquote><p>Apurar o imposto do mês e enviar a guia para o cliente\.<\/p><\/blockquote>/);
assert.match(html, /<h2>DESCRIÇÃO<\/h2>/);
assert.match(html, /<strong>Movimentos &#62; Apuração<\/strong>/);

// "    - a. Se houver: x" vira lista aninhada dentro do item 2
assert.match(html, /<li>Conferir a compensação\.<ul><li>a\. Se houver: x<\/li><li>b\. Se não houver: seguir para o passo 3\.<\/li><\/ul><\/li><li>Fim do processo\.<\/li><\/ol>/);

// link com rótulo: data-link com a URL e sem href, para o WebView nunca navegar sozinho
assert.match(html, /<a data-link="https:\/\/x" role="link" tabindex="0">Tutorial Domínio<\/a>/);
assert.doesNotMatch(html, /href=/);

// HTML do texto aparece escapado
const mal = markdownPop("Texto <script>alert(1)</script> e [x](javascript:alert(1))");
assert.doesNotMatch(mal, /<script>/);
assert.match(mal, /&#60;script&#62;/);
assert.doesNotMatch(mal, /data-link="javascript/, "só http(s) vira link");

// lista numerada que recomeça depois de uma imagem continua a contagem
const cont = markdownPop("1. Um.\n2. Dois.\n\n![Tela](a.png)\n\n3. Três.");
assert.match(cont, /<ol start="3"><li>Três\.<\/li><\/ol>/);
assert.doesNotMatch(cont, /<img/, "imagem do pop.md vira referência em texto");

// markdown_so_carrega_imagem_da_sessao: print da sessão sozinho na linha vira figura com o passo
// numerado mais próximo acima; o app troca o span pela imagem
const fig = markdownPop("## DESCRIÇÃO\n\n1. Abrir.\n2. Clicar em **Gravar**.\n    ![Tela de <gravação>](crops/c1.png)\n3. Conferir.\n    - a. Se houver: x.\n        ![](shots/001.png)\n4. Fim.");
assert.match(fig, /<li>Clicar em <strong>Gravar<\/strong>\.<figure class="print-pop" data-print="crops\/c1\.png" data-passo="2"><span class="print-carregando">Tela de &#60;gravação&#62;<\/span><\/figure><\/li><li>Conferir\./);
assert.match(fig, /<figure class="print-pop" data-print="shots\/001\.png" data-passo="3"><span class="print-carregando">Print do passo 3<\/span><\/figure>/, "subnível com marcador continua no passo do número");
assert.doesNotMatch(fig, /<br><figure/, "a figura é bloco: sem quebra de linha antes");
const solta = markdownPop("Texto antes.\n\n![Tela](crops/c1.png)");
assert.match(solta, /<p>Texto antes\.<\/p><figure class="print-pop" data-print="crops\/c1\.png"><span class="print-carregando">Tela<\/span><\/figure>/, "sem passo acima: figura sem data-passo");
assert.doesNotMatch(markdownPop("1. Um.\n\n## LINK TUTORIAL\n\n![Tela](crops/c1.png)"), /data-passo/, "o título encerra a contagem dos passos");
for (const mau of ["../x.png", "https://x/y.png", "C:\\x.png", "crops/../pop.md", "crops/", "crops/./c1.png", "/crops/c1.png", "shots/a\\b.png", "crops//c1.png"]) {
  const h = markdownPop(`1. Passo.\n    ![Tela](${mau})`);
  assert.doesNotMatch(h, /<figure/, `fora da sessão não vira figura: ${mau}`);
  assert.match(h, /<span class="img-ref">Imagem: Tela<\/span>/, mau);
}
assert.doesNotMatch(markdownPop("Veja ![Tela](crops/c1.png) aqui."), /<figure/, "imagem no meio da frase continua texto");
// quem desenha a figura pode trocar o HTML (o painel põe a barra de edição)
assert.equal(markdownPop("3. Passo.\n    ![a](crops/c1.png)", (rel, passo, legenda) => `[${rel}|${passo}|${legenda}]`), `<ol start="3"><li>Passo.[crops/c1.png|3|a]</li></ol>`);

// passo sem figura: só os de primeiro nível da DESCRIÇÃO (sem o "Fim do processo.") ganham o gancho, no fim do passo
const sem = (passo) => `[+${passo}]`;
const desc = "1. Abrir.\n\n## DESCRIÇÃO\n\n1. Abrir.\n2. Clicar.\n    ![Tela](crops/c1.png)\n3. Conferir.\n    - a. Se houver: x.\n    - Obs.: y.\n4. Anexar.\n    ![Tela](material/x.png)\n5. Fim do processo.\n\n## OBSERVAÇÕES DO PROCEDIMENTO\n\n1. Nota.";
const comGancho = markdownPop(desc, undefined, sem);
assert.deepEqual([...comGancho.matchAll(/\[\+(\d+)\]/g)].map((m) => Number(m[1])), [1, 3], "fora da DESCRIÇÃO, com figura, com imagem de fora ou no fim: sem gancho");
assert.match(comGancho, /<li>Abrir\.\[\+1\]<\/li><li>Clicar\./);
assert.match(comGancho, /<li>Conferir\.<ul><li>a\. Se houver: x\.<\/li><li>Obs\.: y\.<\/li><\/ul>\[\+3\]<\/li><li>Anexar\./, "o gancho vem depois dos subitens do passo, ainda dentro dele");
// último passo antes de um título ou do fim do texto também fecha com o gancho
assert.match(markdownPop("## DESCRIÇÃO\n\n1. Um.\n    - Obs.: x.\n\n## OUTRA", undefined, sem), /<li>Um\.<ul><li>Obs\.: x\.<\/li><\/ul>\[\+1\]<\/li><\/ol><h2>OUTRA/);
assert.match(markdownPop("## DESCRIÇÃO\n\n1. Um.\n    linha recuada", undefined, sem), /<li>Um\.<br>linha recuada\[\+1\]<\/li><\/ol>$/);
assert.doesNotMatch(markdownPop(desc), /\[\+/, "sem gancho, nada muda");

// campos da tabela para a placa
assert.deepEqual(camposPop(pop), { "Código": "FIS-33", "Cargo responsável": "Assistente", "Periodicidade": "Mensal" });
assert.deepEqual(camposPop("sem tabela"), {});

console.log("markdown ok");
