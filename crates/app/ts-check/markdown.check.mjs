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

// campos da tabela para a placa
assert.deepEqual(camposPop(pop), { "Código": "FIS-33", "Cargo responsável": "Assistente", "Periodicidade": "Mensal" });
assert.deepEqual(camposPop("sem tabela"), {});

console.log("markdown ok");
