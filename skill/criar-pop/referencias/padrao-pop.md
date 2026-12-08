# Padrão do POP

É o padrão dos 32 POPs de Fiscal e Pessoal já publicados. Todo POP criado ou editado pela skill segue isto.

## Página na wiki

- **Título:** `<CÓD> · <Nome>` (código, espaço, ponto médio `·`, espaço, nome). Ex.: `FIS-09 · Simples Nacional - DAS`.
- **Ícone:** um emoji do assunto (ex.: 🧾 guia/imposto, 👥 folha, 📑 obrigação acessória, 🏢 empresa/legalização, 💰 financeiro). Páginas de processo (páginas-mãe) **não** têm ícone.
- **Lugar:** filha da página de processo, na collection do departamento.
- **Conteúdo, nesta ordem:**

```markdown
📄 **PDF do POP:** [POP FIS-09 - Simples Nacional - DAS.pdf](https://wiki.auster.local/api/attachments.redirect?id=<id>)

> <frase do OBJETIVO>

| Campo | Valor |
|---|---|
| Código | FIS-09 |
| Cargo responsável | Assistente |
| Periodicidade | Mensal |
| Competência | Mês anterior |
| Regime tributário | Simples Nacional |
| Complexidade | Média |
| Prazos | Início: …; Meta: …; Legal: … |   ← só se houver

---

## OBJETIVO
## MATERIAIS E SISTEMAS NECESSÁRIOS
## DOCUMENTOS GERADOS
## LINK TUTORIAL
## RECOMENDAÇÕES
## DESCRIÇÃO
## OBSERVAÇÕES DO PROCEDIMENTO   ← opcional
```

### `pop.md` x página

- O `pop.md` é a página **sem** a linha `📄 **PDF do POP:** …` (o `validar` rejeita essa linha). Ela só entra na publicação, depois do anexo enviado com HTTP 204: `📄 **PDF do POP:** [<nome do arquivo PDF>](<url do anexo>)` + linha em branco + o resto.
- Nunca comece com título `#` (o título é campo separado da página).
- Seções: exatamente estes nomes, em MAIÚSCULAS, com `##`, nesta ordem. POP novo usa **RECOMENDAÇÕES** (nunca "RECOMENDAÇÃO POTENCIALIZE") e **LINK TUTORIAL** (nunca "LINKS RELACIONADOS").
- Tabela: os seis primeiros campos são obrigatórios e não podem ficar vazios; `Prazos` só se houver. A frase da citação `>` é a mesma do OBJETIVO.

## O que vai em cada seção

| Seção | Conteúdo |
|---|---|
| OBJETIVO | Uma ou duas frases: o que o processo faz e para quem. |
| MATERIAIS E SISTEMAS NECESSÁRIOS | Lista `-` dos sistemas, portais, planilhas e documentos de entrada. |
| DOCUMENTOS GERADOS | Lista `-` do que o processo produz (guias, recibos, relatórios). Se não gera nada, escreva "Não se aplica." |
| LINK TUTORIAL | Links com rótulo (um por linha). Sem tutorial, escreva "Não se aplica." |
| RECOMENDAÇÕES | Boas práticas que a pessoa deu (ex.: rodar em lote, conferir antes de enviar). Sem recomendações, escreva "Não se aplica." |
| DESCRIÇÃO | Os passos (regras abaixo). Último passo: `Fim do processo.` |
| OBSERVAÇÕES DO PROCEDIMENTO | Opcional: cuidados, exceções, contexto que não é passo. |

Nunca preencha uma seção com conteúdo inventado para "não ficar vazia".

## Regras do conteúdo

- **DESCRIÇÃO:** lista numerada `1.`, `2.`…; subníveis com **4 espaços** por nível. Subitens rotulados com letra ou romano escrevem-se `- a. …` / `- i. …` (o markdown não reconhece `a.` como lista e o Outline juntaria as linhas). Até 4 níveis (o 4º sai como marcador no PDF).
- **Uma ação por passo.** Verbo de ação no início, no estilo imperativo dos POPs publicados ("Acessar o módulo **Escrita Fiscal**", "Clicar em **Gravar**").
- Nome de tela, botão, menu, campo ou aba em **negrito**, escrito exatamente como aparece no material (caminho de menu: `**Movimentos > Apuração**`).
- Observação dentro de um passo: linha própria, um nível abaixo, começando com `Obs.:` (ex.: `    - Obs.: …`).
- Tabela dentro de um passo (ex.: campos de um formulário e o que preencher em cada um): tabela Markdown logo abaixo do passo, recuada 4 espaços como subnível, com linha de cabeçalho. O PDF desenha a tabela no passo e a numeração continua depois dela.
- Decisão: escreva os dois caminhos e o desfecho de cada um (`- a. Se houver compensação: …` / `- b. Se não houver: seguir para o passo 6.`).
- O último item da DESCRIÇÃO é exatamente `Fim do processo.`
- Português do Brasil. Nada de passos, telas, sistemas, prazos ou responsáveis que o material ou a pessoa não deram.

### Links

- **Sempre hyperlink com nome, nunca URL solta.**
- URL do suporte do Domínio: na seção LINK TUTORIAL, `[Tutorial Domínio: <palavraChave>](url)`; no meio do passo, `([Tutorial Domínio](url))` no fim da frase.
- Sites públicos pelo nome: `e-CAC`, `Sicalc`, `FGTS Digital`, `Portal do Simples Nacional`, `Empregador Web (MTE)`, `gov.br`.
- `Rótulo: URL` → `[Rótulo](URL)`. A mesma URL não se repete na mesma linha.
- Citação a outro POP ("POP PES-10") vira link para a página dele na wiki, se existir (o `normalizar` faz isso com o `pops.json`).
- O `normalizar` converte a maioria desses casos sozinho; o `validar` acusa o que sobrar (`url_solta`).

### Não incluir

- Status ou link do PRIA (linhas "Status no PRIA", "POP no PRIA").
- Rodapé de "Fonte".
- Bloco "Na planilha Levantamento de Processos…".

## Dados sensíveis

Nunca publicar (texto, imagens ou PDF):
- CPF;
- CNPJ, nome ou e-mail de cliente;
- valores monetários de cliente;
- senhas, tokens;
- usuário de login.

Use exemplos genéricos no lugar dos valores reais ("informar o CNPJ do cliente", "digitar a senha do certificado"). O `validar` avisa (`dado_sensivel`) quando acha CPF, CNPJ, e-mail, valor em reais (`R$ 1.234,56`) ou a palavra "senha": mostre cada aviso à pessoa e resolvam juntos antes de publicar (a palavra "senha" numa instrução genérica pode ficar, com a confirmação dela).

## Imagens (só se a pessoa pedir)

Por padrão os prints servem **só para você entender** o processo e não entram no POP. Se a pessoa pedir prints no POP:

1. **Antes de incluir, olhe o print procurando dado sensível** (CPF, CNPJ, nome de cliente, valores, logins, e-mails). Se houver, avise e peça outro print sem esses dados. Não tarje nem recorte automaticamente. (Exceção: no modo app, quando a pessoa pede para cobrir o dado, a tarja segue o item 14 do Modo app do `SKILL.md`.)
2. Formatos: PNG ou JPG. Copie o arquivo para `<PASTA>` (ou subpasta) e escreva no `pop.md`, **sozinho na linha**, logo abaixo do passo e recuado como subnível:
   ```markdown
   3. Clicar em **Processar período**.
       ![Tela de apuração com o botão Processar período](apuracao.png)
   ```
   O caminho é relativo à pasta do `pop.md`. Imagem no meio de uma frase quebra o PDF.
3. Na wiki, cada imagem vira anexo: `create_attachment(name=<arquivo>, contentType="image/png" ou "image/jpeg", size=<bytes>)`, salve a resposta em `<PASTA>\resposta.json`, rode `<PY> "<SKILL>\scripts\anexar.py" "<PASTA>\resposta.json" "<imagem>"` e use a `url` só com HTTP 204 (falhou: nova autorização e uma nova tentativa). Guarde arquivo → URL em `imagens` no `estado.json` e não reenvie o que já subiu.
4. O texto da página é o `pop.md` com `(arquivo.png)` trocado por `(<url do anexo>)`.
5. O PDF tem de caber no limite do Outline (1 MB). Se `cabe_no_outline` vier `false`, combine com a pessoa reduzir ou tirar imagens.

## Exemplo de formato

Exemplo **só de forma** (não copie conteúdo; tudo do POP real vem do material e da pessoa):

```markdown
> Apurar o imposto do mês e enviar a guia para o cliente.

| Campo | Valor |
|---|---|
| Código | FIS-33 |
| Cargo responsável | Assistente |
| Periodicidade | Mensal |
| Competência | Mês anterior |
| Regime tributário | Simples Nacional |
| Complexidade | Média |

---

## OBJETIVO

Apurar o imposto do mês e enviar a guia para o cliente.

## MATERIAIS E SISTEMAS NECESSÁRIOS

- Software Domínio
- Digisac

## DOCUMENTOS GERADOS

- Guia do imposto
- Recibo da apuração

## LINK TUTORIAL

- [Tutorial Domínio: apuração](https://suporte.dominioatendimento.com/central/faces/solucao.html?codigo=7347&palavraChave=apura%C3%A7%C3%A3o&modulosSelecionados=0)

## RECOMENDAÇÕES

- Processar as empresas sem particularidades em lote.

## DESCRIÇÃO

1. Acessar o Software Domínio no módulo **Escrita Fiscal**.
2. Selecionar a empresa.
3. Realizar a apuração. ([Tutorial Domínio](https://suporte.dominioatendimento.com/central/faces/solucao.html?codigo=7347))
    - a. Se for pela rotina automática: conferir se foi realizada.
    - b. Se for manual:
        - i. Acessar **Movimentos > Apuração**.
        - ii. Informar a competência no campo **Período**.
        - iii. Clicar em **Processar período**.
    - Obs.: Conferir o faturamento antes de processar.
4. Salvar a guia e o recibo na pasta do cliente.
5. Enviar a guia para o cliente pelo Digisac.
6. Fim do processo.

## OBSERVAÇÕES DO PROCEDIMENTO

1. Empresas com produtos monofásicos exigem conferência adicional da receita informada.
```
