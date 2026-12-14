---
name: criar-pop
description: Cria e edita POPs (Procedimentos Operacionais Padrão) na wiki Auster (Outline), no padrão dos POPs já publicados e com o PDF no layout da Auster anexado. Use quando a pessoa pedir para criar POP, editar POP, documentar um procedimento operacional padrão, atualizar um POP existente ou chamar /criar-pop.
---

# criar-pop

Conduz uma pessoa **não técnica** (gestor ou membro de departamento, Windows, Claude Code) do material bruto até um POP revisado por ela, publicado na collection certa da wiki (`wiki.auster.local`) com o PDF no layout da Auster anexado. Também edita POPs existentes.

Chamada como `/criar-pop app <ação>` (pelo app Pops, sem ninguém no chat): siga também a seção **Modo app**, no fim, que troca só o que ela diz.

Referências (leia quando a fase pedir):
- `referencias/ambiente.md`: Fase 0 (MCP, Python, LibreOffice, instalação com permissão).
- `referencias/padrao-pop.md`: padrão da página, regras do conteúdo, dados sensíveis, imagens, exemplo. **Leia antes de escrever qualquer `pop.md`.**
- `referencias/entrevista.md`: pontas soltas a fechar e campos da tabela a confirmar.

## Como falar com a pessoa

- Português do Brasil, linguagem simples. Nada de "markdown", "JSON", "script", "MCP", "API", ids ou nomes de ferramentas.
- **Uma pergunta por vez.** Espere a resposta antes da próxima.
- Nunca cole saída de script, JSON ou listas de caminhos. Traduza: "o PDF ficou pronto, está em …" (um caminho só, quando ela precisar abrir o arquivo).
- Erro técnico vira frase simples e um próximo passo claro.

## Regras que não se quebram

1. **Nunca publicar sem aprovação explícita** da pessoa ("pode publicar", "ok", "está certo, publica"). Na dúvida, pergunte.
2. **Nunca inventar** passos, telas, menus, botões, sistemas, prazos ou responsáveis que o material ou a pessoa não deram. Faltou? Pergunte.
3. **Nunca publicar dado sensível** (texto, imagem ou PDF). Ver `referencias/padrao-pop.md`.
4. **Nunca instalar nada sem permissão.** Recusou → encerre dizendo o que falta.
5. **Não criar página duplicada** nem mexer em páginas que não sejam o POP em trabalho (única exceção: o link opcional de POP de dois departamentos e a página de processo nova, combinados na Fase 4 e feitos nas Fases 4 e 6, com o "sim" da pessoa).
6. **Linha do PDF só depois de HTTP 204** no envio do anexo.
7. **POP publicado nunca volta a rascunho** (nunca `publish=false` numa página publicada).
8. Não usar o sufixo `-C` (ex.: `FIS-C01`) em código novo.

## Convenções técnicas

- `<SKILL>` = pasta desta skill (o "Base directory" mostrado ao carregar a skill; normalmente `C:\Users\<usuário>\.claude\skills\criar-pop`). Use sempre o caminho absoluto.
- `<PY>` = comando do Python achado na Fase 0 (`python`, `py -3` ou o caminho completo do `python.exe`).
- `<PASTA>` = pasta de trabalho do POP (abaixo).
- **Rode todos os comandos (scripts Python, `curl.exe`, caminhos com `\`) com a ferramenta PowerShell, não com a Bash.** Ponha entre aspas duplas todo caminho com espaço ou acento.
- Scripts: `<PY> "<SKILL>\scripts\<script>.py" …`. Comece o comando com `[Console]::OutputEncoding=[Text.Encoding]::UTF8;` para os acentos da saída virem certos.
- Ferramentas da wiki: `mcp__Wiki_Auster__*` (servidor **tem de** se chamar `Wiki_Auster`). URLs relativas devolvidas pela wiki (começando com `/`) ganham o prefixo `https://wiki.auster.local`.
- Falha de permissão é erro devolvido por `create_document`/`update_document` (forbidden, sem permissão): diga à pessoa que ela precisa de permissão de **edição** na collection do departamento e que deve pedir à TI. Pare ali; o estado fica salvo para retomar.
- Já um resultado diferente de 204 do `anexar.py` (ex.: 403 "Policy Condition failed") é falha no envio do arquivo para o armazenamento, **não** falta de permissão de edição: trate pelo caminho de nova tentativa da Fase 6, passo 3e.

### Pasta de trabalho e retomada

- `<DOCS>` = pasta Documentos real da pessoa: `[Environment]::GetFolderPath('MyDocuments')` no PowerShell (cobre a pasta redirecionada para o OneDrive). Use sempre `<DOCS>`, nunca `%USERPROFILE%\Documents` literal, tanto para criar quanto para procurar pastas.
- Local: `<DOCS>\POPs\<CÓD> - <nome>\` (tire do nome os caracteres `<>:"/\|?*`).
- Enquanto o código não existe (criação, Fases 1–3), use `<DOCS>\POPs\novo-AAAA-MM-DD-HHMM\` e renomeie para `<CÓD> - <nome>` quando o código for confirmado (Fase 4).
- Conteúdo: `material\` (cópia do que a pessoa mandou), `pop.md`, os `.docx`/`.pdf` gerados, `estado.json`, `enviado.md` (último texto que a skill mandou para a página), `original.md` (edição), `resposta.json` (temporário do anexo), `pops.json` (quando houver citação a outro POP).
- `estado.json` (atualize a cada mudança de fase e a cada id novo):
  ```json
  {"modo": "criar|editar", "fase": "…", "doc_id": null, "codigo": null, "titulo": null,
   "collection_id": null, "parent_id": null, "attachment_id": null,
   "departamento": null, "icone": null, "processo_novo": false,
   "processo_outro_depto": null, "imagens": {}}
  ```
  `titulo` é o nome sem código (ex.: `Simples Nacional - DAS`); `departamento` é o nome que sai na capa do PDF; `imagens` mapeia arquivo local → URL do anexo na wiki; `processo_novo` marca página de processo criada nesta sessão (registro; ela já nasce publicada); `processo_outro_depto` é o id da página de processo do outro departamento que recebe o link (Fase 4, passo 5; `null` se não houver).
  Fases: `material`, `internet`, `entrevista`, `localizacao`, `rascunho`, `publicacao`, `concluido` (criação); `edicao-preparo`, `edicao-aplicar`, `concluido` (edição).

### Texto da página lido com `fetch`

O resultado do `fetch` traz um bloco de dados (id, título, datas…) grudado **antes** do texto da página. Descarte tudo antes do texto: ele começa na linha `📄 **PDF do POP:** …` ou, se a página não tiver essa linha, na citação `>` ou na tabela. Nunca grave esse bloco em `pop.md`, `original.md` ou nos arquivos de comparação.

### Antes de todo `update_document` com `editMode="replace"`

Alguém (a própria pessoa ou um colega) pode ter mudado a página direto na wiki. O `replace` apagaria isso sem aviso. Por isso, antes de **cada** `replace`:
1. `fetch` da página. Pegue só o texto (seção acima), tire a linha `📄 **PDF do POP:** …` e a linha em branco seguinte, e salve em `<PASTA>\comparar-wiki.md`.
2. Copie a referência para `<PASTA>\comparar-skill.md`: `<PASTA>\enviado.md` (o último texto que a skill mandou) ou, no Modo edição, `<PASTA>\original.md` enquanto não houver `enviado.md` desta edição (também sem a linha do PDF).
3. Rode `normalizar` nos dois arquivos de comparação (com `--pops-wiki` se houver `pops.json`) e compare o **conteúdo**: palavras, passos, tabela, links, imagens. Diferenças só de formatação da wiki (marcador `*` ou `-`, recuo, `\` antes de pontuação, linhas em branco) não contam.
4. Igual → siga com o `replace`.
5. Diferente → diga à pessoa, em palavras simples, o que mudou na página (ex.: "na wiki, o passo 4 ganhou a frase …"; "a seção RECOMENDAÇÕES ganhou um item"). Pergunte se pode levar essas mudanças para o POP.
   - Sim → incorpore no `pop.md`, rode `normalizar` e `validar` (Fase 5, passos 3–4), gere o PDF de novo (Fase 5, passo 7), mostre o resumo do que entrou e confirme o "ok" de novo antes do `replace`.
   - Não → avise que essas mudanças serão substituídas (continuam no histórico de revisões da wiki) e só siga com o "ok" dela.
6. Depois de todo `create_document` ou `update_document` que manda texto, grave o texto da página enviado (sem a linha do PDF) em `<PASTA>\enviado.md`. Apague os dois arquivos `comparar-*.md`.

## Abertura

1. **Retomada:** procure `<DOCS>\POPs\*\estado.json` com `fase` diferente de `concluido`. Se houver, diga qual POP ficou pela metade (código/nome e em que ponto parou) e pergunte se quer continuar. Sim → leia `estado.json`, `pop.md` e o material, faça a Fase 0 e siga da fase salva (se houver `doc_id`, faça `fetch` para conferir o estado real da página).
2. Pergunte: **criar um POP novo** ou **editar um POP que já existe**?
3. Faça a **Fase 0**. Depois siga para a Fase 1 (criar) ou para o **Modo edição**.

## Fase 0: Ambiente (sempre; completa na 1ª vez)

Siga `referencias/ambiente.md`. Em resumo:
1. Teste a wiki com `mcp__Wiki_Auster__list_collections`. Sem a ferramenta → pedir permissão, rodar `claude mcp add --transport http --scope user Wiki_Auster https://wiki.auster.local/mcp`, orientar `/mcp` → `Wiki_Auster` → login no navegador → reiniciar o Claude Code e chamar `/criar-pop` de novo. Pare até ela voltar.
2. Ache o Python (≥ 3.10) e rode `<PY> "<SKILL>\scripts\ambiente.py"`.
3. Para cada item em `faltando`: explique para que serve, peça permissão e só então rode o comando `winget` de `comandos_instalacao`. Recusou → encerre dizendo o que falta. Rode `ambiente.py` de novo para confirmar.

Quando tudo estiver ok, não comente detalhes; diga só que está tudo pronto.

## Fase 1: Material existente (antes de qualquer outra pergunta)

1. Pergunte se já existe algum POP, manual ou material do processo: prints (imagens), PDF, Word (com ou sem prints) ou texto colado. Peça que ela arraste o arquivo para o chat ou diga onde ele está.
2. Crie `<PASTA>` e copie o material para `<PASTA>\material\`.
3. Analise **tudo antes de perguntar qualquer coisa**:
   - Imagens: leia com a ferramenta Read.
   - PDF: leia com Read (use `pages` em PDFs grandes); prints embutidos aparecem na leitura.
   - Word: `<PY> "<SKILL>\scripts\extrair_docx.py" "<arquivo.docx>" "<PASTA>\material\imagens-<nome>"` → use `texto` e leia **cada** caminho de `imagens` com Read para enxergar os prints (vêm na ordem em que aparecem no documento). Se o script falhar (saída `1`, ex.: Word antigo `.doc`) ou se as imagens vierem em `.emf`/`.wmf` (que não dá para ler), peça que ela abra o arquivo no Word, salve como **PDF** ou **.docx** e mande de novo.
   - Texto colado: salve em `<PASTA>\material\texto.txt`.
4. Monte o entendimento: objetivo, sistemas, passos na ordem, decisões (se sim / se não), documentos que entram e que saem, quem executa, prazos.
5. Relate em linguagem simples o que entendeu e o que ficou faltando. Se viu dado sensível nos prints (CPF, CNPJ, nome de cliente, valores, logins), diga que **não** vai para o POP.
6. Sem material: siga para a Fase 2.

## Fase 2: Manual da internet

1. Pergunte se existe manual na internet sobre o processo (ex.: central de soluções do Domínio, gov.br, Receita).
2. Se sim, baixe com o curl do Windows:
   `C:\Windows\System32\curl.exe -L -s -o "<PASTA>\material\internet-1.html" "<url>"` e leia o arquivo.
3. Se o conteúdo vier vazio ou só com código de página (montada por script), diga isso e peça um print ou PDF da página.
4. Avalie se serve para o processo da Auster (versão do sistema, mesmo módulo, mesmo fluxo). Diga o que vai aproveitar, o que descartou e por quê.
5. A URL útil vai para a seção **LINK TUTORIAL** do POP.

## Fase 3: Entender o processo

- **Com material** (Fases 1 e/ou 2): vá direto ao rascunho; pergunte só o indispensável (pontas soltas e campos da tabela que faltam), uma pergunta por vez.
- **Sem material:** peça que a pessoa descreva o processo com as palavras dela, do começo ao fim. Depois entreviste **uma pergunta por vez** com `referencias/entrevista.md` até não sobrar ponta solta.
- Campos da tabela que não apareceram: pergunte ou proponha um valor para ela confirmar (`referencias/entrevista.md`).
- Pergunte uma vez se ela quer **prints no POP** (padrão: não; os prints só servem para você entender). Se quiser, siga a seção de imagens de `referencias/padrao-pop.md`.

## Fase 4: Localização na wiki

1. `list_collections` e pergunte o departamento (ou deduza e confirme). Prefixo e nome da capa:

   | Collection | Prefixo | Departamento na capa |
   |---|---|---|
   | Fiscal | FIS | Fiscal |
   | Pessoal | PES | Pessoal |
   | Contábil | CON | Contábil |
   | Legalização | LEG | Legalização |
   | Financeiro | FIN | Financeiro |
   | TI-Operacional | TI | TI |

   Outra collection existente → pergunte o prefixo (3 letras, guarde em MAIÚSCULAS) e o nome do departamento que sai na capa do PDF.
   Departamento **sem collection** → pare: a skill não cria collections; oriente a pedir à TI que crie a collection (e dê permissão de edição). O estado fica salvo.
2. `list_collection_documents(collectionId)` → árvore. Páginas de processo são as páginas-mãe dos POPs (ex.: "Apuração de Impostos", "Folha de Pagamento"). Proponha em qual o POP entra e confirme.
   - **Duplicidade:** se já houver POP com o mesmo assunto (árvore ou `list_documents(query=<nome>)`), mostre e pergunte se ela quer **editar** o existente (vá ao Modo edição) em vez de criar outro.
   - Nenhum processo serve → proponha criar uma página de processo nova. Explique antes: ela aparece **já agora** na collection, só com o título e uma frase de introdução; o POP continua rascunho até o "ok" dela. (A wiki não aceita criar o POP dentro de uma página que ainda é rascunho, por isso a página de processo nasce publicada.) Só com o "sim" explícito: `create_document(collectionId, title=<nome do processo>, text=<1 frase de introdução>, publish=true)`, **sem ícone**, sem mais conteúdo. Guarde o id em `parent_id` e `processo_novo: true`. Se ela desistir depois, veja "Se a pessoa desistir".
   - Não altere a página de processo (tabelas, listas) além do previsto aqui.
3. **Código:** colete dos títulos da árvore os códigos do prefixo (`FIS-09 · …` → `FIS-09`) e rode
   `<PY> "<SKILL>\scripts\codigos.py" <PREFIXO> --wiki <COD1>,<COD2>,…` (prefixo em MAIÚSCULAS; os códigos do PRIA já vêm reservados no pacote). Se a árvore não tiver nenhum código desse prefixo, **omita o `--wiki` inteiro** (`--wiki` vazio faz o script falhar). Confira com `list_documents(query=<código>)` que nada usa o código sugerido. Proponha e a pessoa confirma (ou escolhe outro livre).
4. **Nome e ícone:** proponha o nome do POP (curto, como os atuais) e um emoji do assunto. Título da página = `<CÓD> · <Nome>` (ponto médio).
5. **POP de dois departamentos:** uma página só, na collection do departamento dono. Pergunte se ela quer um **link** para o POP na página de processo do outro departamento (nunca cópia). Se sim, rode `list_collection_documents` da collection do outro departamento, mostre as páginas de processo e confirme com ela **qual** recebe o link; guarde o id dela em `processo_outro_depto` e faça o acréscimo depois da publicação (Fase 6, passo 6).
6. Renomeie a pasta para `<CÓD> - <Nome>` e grave `codigo`, `titulo`, `collection_id`, `parent_id`, `departamento`, `icone` no `estado.json`.

## Fase 5: Rascunho

1. Escreva `<PASTA>\pop.md` seguindo **exatamente** `referencias/padrao-pop.md` (sem a linha do PDF, sem título H1).
2. Se o texto cita outro POP ("POP PES-10"), monte `<PASTA>\pops.json` com `{"PES-10": "<url da página na wiki>"}` para os que existem.
3. `<PY> "<SKILL>\scripts\pop_md.py" normalizar "<PASTA>\pop.md" [--pops-wiki "<PASTA>\pops.json"]`
4. `<PY> "<SKILL>\scripts\pop_md.py" validar "<PASTA>\pop.md"` → corrija todo `erro` e valide de novo. Cada aviso `dado_sensivel`: mostre à pessoa em palavras simples e resolva com ela (troque por exemplo genérico ou remova) antes de seguir.
5. Imagens (só se ela pediu): envie cada uma como anexo (seção de imagens de `padrao-pop.md`) e guarde em `imagens`. O texto da página = `pop.md` com cada `![legenda](arquivo.png)` trocado pela URL do anexo.
6. Crie o rascunho: `create_document(collectionId, parentDocumentId=<parent_id>, title="<CÓD> · <Nome>", icon=<emoji>, text=<texto da página>, publish=false)`. Grave `doc_id`, `fase: rascunho` e o texto enviado em `<PASTA>\enviado.md`.
7. Gere o PDF: `<PY> "<SKILL>\scripts\gerar_pdf.py" "<PASTA>\pop.md" --titulo "<Nome>" --departamento "<Departamento>"`
   - saída `1` = erro de validação (nada gerado): corrija o `pop.md` e repita.
   - saída `2` = falha na conversão: tente de novo uma vez; persistindo, explique e peça para fechar o LibreOffice se estiver aberto.
   - saída `3` = o PDF ou o Word do POP está aberto em outro programa (a mensagem diz qual arquivo): peça para ela fechar esse arquivo e gere de novo.
   - saída `4` = comando montado errado (argumento faltando): corrija o comando e rode de novo; não envolva a pessoa.
   - saída `5` = problema no texto do POP ou numa imagem (a mensagem diz qual: imagem que não existe, formato que não é PNG/JPG, imagem no meio de uma frase, `pop.md` não encontrado): diga à pessoa em palavras simples o que está errado (ex.: "o print da tela de cadastro não está mais na pasta"), corrija o `pop.md` ou a imagem e gere de novo. Não é problema do LibreOffice.
   - `cabe_no_outline: false` (> 1 MB, limite do Outline): com imagens, reduza ou retire imagens, com o "ok" da pessoa. Sem imagens, explique que o PDF passou do limite da wiki, **não** publique (nem aplique, na edição) e oriente procurar a TI; o estado fica salvo.
8. Mostre: o link do rascunho (diga que só ela vê, ainda não publicado), o caminho do PDF para conferir e um resumo curto (seções, número de passos, sistemas). Peça para ela revisar.
9. **Ajustes:** altere o `pop.md`, repita 3–4, confira mudanças feitas direto na wiki ("Antes de todo `update_document` com `editMode="replace"`"), atualize o rascunho com `update_document(id, text=<texto da página>, editMode="replace")` (título/ícone só se mudarem), grave `enviado.md` e regenere o PDF. Repita até o "ok".

## Fase 6: Publicação (só com aprovação explícita)

1. Confirme o "ok" explícito. Grave `fase: publicacao`.
2. Confira mudanças feitas direto na wiki no rascunho ("Antes de todo `update_document` com `editMode="replace"`"); o que entrar no `pop.md` precisa do "ok" dela de novo.

   **Reconfira o código** (outra pessoa pode ter publicado um POP com o mesmo código enquanto este era rascunho; rascunhos de outras pessoas não aparecem na Fase 4): `list_documents(query=<CÓD>)` e `list_collection_documents(collection_id)`. Se outra página que não seja `doc_id` já usa o código:
   - rode `codigos.py` de novo com os códigos atuais da árvore (Fase 4, passo 3) e explique em palavras simples: "outro POP foi publicado com o código FIS-33 enquanto o seu estava em rascunho; o seu passa a ser FIS-34". Espere o "ok" (ou outro código livre que ela escolher);
   - troque o código na tabela do `pop.md`, o título do rascunho (`update_document(id, title="<CÓD novo> · <Nome>")`, sem mexer no texto), o nome da pasta (`<CÓD novo> - <Nome>`) e `codigo` no `estado.json`; apague da pasta o PDF e o Word com o código antigo.

   Depois valide e gere o PDF final (Fase 5, passos 4 e 7); o nome do PDF acompanha o código. Precisa de `cabe_no_outline: true`.
3. **Anexar o PDF:**
   a. `create_attachment(name=<nome do arquivo PDF, ex.: "POP FIS-33 - Nome.pdf">, contentType="application/pdf", size=<bytes>)`.
   b. Salve a resposta da ferramenta, sem alterar nada, em `<PASTA>\resposta.json`.
   c. `<PY> "<SKILL>\scripts\anexar.py" "<PASTA>\resposta.json" "<caminho do PDF>"`.
   d. `http` 204 → use `url` (prefixe o host se for relativa) e grave `attachment_id` (o `id` do anexo na resposta).
   e. Outro resultado → peça um novo `create_attachment` (nova autorização) e repita **uma vez**. Falhou de novo → **não** coloque a linha do PDF e **não** publique; explique que o envio do PDF falhou, que o rascunho continua salvo e que dá para tentar de novo chamando `/criar-pop` (retomada) e que, se continuar falhando, vale avisar a TI. Se um envio falhou depois de criar o anexo, mencione que pode ter ficado um anexo vazio na wiki (sem efeito na página).
4. Publique o POP (a conferência de mudanças na wiki foi feita no passo 2): `update_document(id=<doc_id>, editMode="replace", text="📄 **PDF do POP:** [<nome do PDF>](<url>)\n\n" + <texto da página>, publish=true)` e grave `enviado.md`.
5. **Confira lendo de volta** (`fetch` do documento): título `CÓD · Nome`, ícone, linha do PDF no topo, seções na ordem, publicado, na página de processo certa. Algo errado → corrija com `update_document` e confira de novo.
6. POP de dois departamentos, se ela pediu o link: use a página `processo_outro_depto` do `estado.json` (se estiver vazia, liste a árvore da collection do outro departamento, confirme com ela qual página e grave o id antes), faça `fetch` dela e `update_document(id, editMode="append", text="\n- [<CÓD> · <Nome>](<url do POP>)")`. Só esse acréscimo.
7. Entregue o link da página publicada e onde ficou o PDF local. Grave `fase: concluido`.

## Se a pessoa desistir

Não apague nada na wiki. Diga o que ficou:
- Rascunho do POP (se já foi criado): só ela vê; pode ser retomado com `/criar-pop` ou apagado por ela na própria wiki.
- Página de processo criada nesta sessão (`processo_novo: true`): avise que ela **continua publicada**, só com o título e a frase de introdução, visível para todos na collection. Pergunte se prefere deixá-la (para um POP futuro) ou pedir à TI que a remova.

Grave a situação no `estado.json` (a pasta fica para uma retomada).

## Modo edição

Mesmas regras de padrão da criação. Página publicada **continua publicada** o tempo todo; nada muda nela antes do "ok".

1. **Localizar:** a pessoa diz o código ou o nome. Busque com `list_documents(query=…)` (ou a árvore da collection) e confirme a página certa com ela (título e departamento).
2. **Ler:** `fetch` da página: markdown, título, ícone, collection, página-mãe, linha do PDF. Crie `<PASTA>` = `<DOCS>\POPs\<CÓD> - <Nome>\`, grave `estado.json` (`modo: editar`, `fase: edicao-preparo`, ids, `departamento` pela tabela da Fase 4; fora dela, o prefixo do código da página (`TI-03` → `TI`); só pergunte o nome da capa se a página não tiver código) e salve como `<PASTA>\original.md` **só o texto da página** (descarte o bloco de dados que vem antes dele; ver "Texto da página lido com `fetch`"). Ao gravar o `original.md`, apague de `<PASTA>` o `enviado.md` e os `comparar-*.md` que existirem: são de uma sessão anterior (ex.: a criação deste POP) e fariam parecer que a página mudou na wiki.
3. **Montar o `pop.md`:** copie o texto da página (sem o bloco de dados do `fetch`) e
   - **remova a linha `📄 **PDF do POP:** …`** e a linha em branco seguinte (ela volta só na aplicação, com o anexo novo; `validar` rejeita essa linha);
   - listas aninhadas vêm do `fetch` com recuo de 3 ou 5 espaços e marcadores `*`: deixe como estão, o `normalizar` (passo 4) corrige; não ajuste à mão;
   - imagens já existentes (`![…](/api/attachments.redirect?id=…)`): baixe cada uma (`fetch(resource="attachment", id=<url>)` → URL assinada → `curl.exe -L -s -o "<PASTA>\material\<arquivo>.png" "<url assinada>"`), troque no `pop.md` pelo arquivo local e guarde o par arquivo → URL original em `imagens`.
4. **Normalizar:** rode `normalizar` (com `pops.json` se houver citações). Se a página é legada do PRIA ("RECOMENDAÇÃO POTENCIALIZE", "LINKS RELACIONADOS", status do PRIA, rodapé "Fonte", bloco "Na planilha Levantamento…"), avise a pessoa que o POP também será ajustado ao padrão novo (seção "RECOMENDAÇÕES", links com nome, sem referências ao PRIA).
5. **Entender o pedido:** a pessoa descreve o que muda; aceite material novo como nas Fases 1 e 2. Se o pedido abrir pontas soltas, entreviste como na Fase 3.
6. **Preparar localmente (sem tocar na página):** aplique as mudanças no `pop.md`, `validar` (Fase 5, passo 4) e gere o PDF novo (Fase 5, passo 7). Mostre um resumo do que muda (seções e passos alterados, acrescentados e removidos, comparando com `original.md`) e o caminho do PDF. Itere até o "ok".
7. **Aplicar (após o "ok"):** grave `fase: edicao-aplicar`.
   - Confira mudanças feitas direto na wiki desde a leitura ("Antes de todo `update_document` com `editMode="replace"`"; referência: o `enviado.md` gravado **nesta sessão de edição**, se houver; senão, o `original.md`). Se algo entrar no `pop.md`, o PDF é gerado de novo antes de anexar.
   - Imagens novas: envie como anexo; imagens antigas reaproveitam a URL original.
   - Anexe o PDF novo (Fase 6, passo 3, com as mesmas regras de falha: sem 204 nada é aplicado, a página continua como estava).
   - `update_document(id, editMode="replace", text="📄 **PDF do POP:** [<nome do PDF novo>](<url nova>)\n\n" + <texto da página>)`, **sem** `publish` (nunca `publish=false`). A linha do PDF antiga é **trocada** pela nova. Grave `enviado.md`.
   - Título e ícone só mudam se a pessoa pediu (mudar código → nome do PDF e título acompanham).
   - Leia de volta com `fetch` e confira (Fase 6, passo 5). Diga que a versão anterior continua no histórico de revisões da wiki. Grave `fase: concluido`.
8. Fora da v1: mover o POP de processo ou de collection. Se pedirem, explique que isso é feito por alguém com acesso na própria wiki.

## Modo app

Ativado por `/criar-pop app <ação>`, com `<ação>` = `criar`, `editar`, `ajustar`, `publicar` ou `aplicar`. Quem roda é o app Pops, sem conversa no chat: a pessoa responde no app. Todo o resto da skill vale (padrão, fases, conferências); só muda o que está abaixo. Não há Abertura: a ação diz o que fazer e a retomada é o `estado.json` da pasta atual (com `doc_id`, faça `fetch` para conferir o estado real da página). Onde o texto da conversa diz "pergunte", "uma pergunta por vez", "confirme com ela", "resolva com ela" ou "espere o ok", aqui isso vira uma rodada de `perguntas.json` (item 3). O que é só aviso ou resumo ("mostre", "diga", "entregue") vai na `mensagem` do `result.json` (item 6).

1. **Pasta de trabalho:** `<PASTA>` é a pasta atual (a sessão do app). `estado.json`, `pop.md`, o PDF (e o Word), `enviado.md`, `original.md`, `pops.json`, `resposta.json` e `comparar-*.md` ficam nela. Sem `<DOCS>\POPs`: não procure, não crie e não renomeie pastas (na Fase 4, passo 6, só grave o `estado.json`). **Nenhum arquivo é apagado nem renomeado** no modo app: os `comparar-*.md` só são sobrescritos na próxima conferência, o `enviado.md` desta pasta é sempre desta sessão (no Modo edição, passo 2, não há o que apagar) e o PDF e o Word com um código antigo ficam na pasta.
2. **Material:** `session.json` (`title`: nome que a pessoa deu ao gravar; `tipo`: `criar` ou `editar`; `alvo`: código ou nome do POP a atualizar; `alvo_id`: id do documento na wiki, quando ela escolheu o POP na lista do app; `escopo`: `inteiro` ou `parte`; `o_que_mudou`: a linha que ela escreveu no `parte`), `registro.md` (cada clique com programa, janela e elemento, e o texto digitado, na ordem), `candidates.json` (os mesmos passos em dados), `crops/` (recorte de cada clique) e `shots/` (prints de contexto). Isso substitui a Fase 1: leia tudo antes de perguntar qualquer coisa (Fase 1, passos 3 e 4) e deixe fora do POP o dado sensível que aparecer. **Sessão de material** (`session.json` com `"origem": "material"`; sem `origem` ou `"gravacao"` é gravação): não há `registro.md`, `candidates.json` nem `shots/`. O material é o `material.json` (`{"arquivos":[{"nome","tipo","bytes","paginas","partes","texto","prints","falha"}],"texto":…}`), com os arquivos em `material/enviado/` e o texto digitado, se houver, em `material/enviado/texto.md`; `tipo` é `pdf`, `docx` ou `texto`. Leia cada arquivo: PDF com `Read` do arquivo inteiro, **nunca com `pages`** (exige poppler, que não existe aqui; o `Read` inteiro dá o texto e a imagem de cada página, então página escaneada se lê pela imagem), e se `partes` não estiver vazio leia cada parte (caminho relativo à pasta atual, ex.: `material/partes-1/Manual-parte-1.pdf`) em vez do original. Um PDF (ou uma parte) por `Read`, nunca dois na mesma mensagem; antes de ler o próximo, anote na sua resposta o que precisa do atual, porque o PDF lido antes sai do contexto quando entra outro (o `Read` descarta com "media removed: request limit"). Word: leia o `.txt` do caminho em `texto`; `texto`/`.md`/`.txt`: leia o arquivo. `falha` preenchida num PDF = a divisão ou a extração de imagens falhou, mas o arquivo continua legível pelo `Read`. Num Word com `texto` nulo, não houve texto extraído: tente `pops-cli py extrair_docx "material/enviado/<nome>" material/docx-leitura` e use o `texto` e as `imagens` da saída; se não der, pergunte numa rodada o que falta. Num Word com `texto`, só os prints não saíram. `prints` são as imagens que vieram dentro dos PDFs e Words (`crops/m###.png`); leia os que ajudarem a entender o procedimento. Isso substitui a Fase 1; dado sensível do material segue a mesma regra. Em `criar`, o `session.json` tem `title` e `tipo`; em `editar`, `alvo`, `alvo_id`, `escopo` (`null` quando veio de material) e `o_que_mudou` (o texto de "O que muda?"); uma criação passada para edição vem com `escopo: "inteiro"` e `o_que_mudou: null`. Prints no POP (se ela quiser, Fase 3): ela escolhe o print de cada passo (item 10); use o arquivo de `crops/` ou `shots/` onde ele está, com o caminho relativo à pasta atual (ex.: `![Tela de apuração](crops/c004.png)`), nunca uma cópia. Na sessão de material os prints são só os `crops/m###.png`. A Fase 2 vira uma pergunta opcional na primeira rodada ("Existe um manual na internet sobre esse processo? Se existir, escreva o endereço."), com as opções `"Não existe manual na internet"` e `"Não sei"`; a URL chega como resposta escrita; com URL, siga a Fase 2 dos passos 2 a 5 (se o conteúdo vier vazio, siga sem ele e diga isso na `mensagem`).
3. **Perguntas:** toda pergunta da conversa vira `perguntas.json` e a execução para ali, sem escrever `result.json` e sem rodar mais nada:
   ```json
   {"perguntas":[{"id":"departamento","pergunta":"Esse POP é de qual departamento?","opcoes":["Fiscal","Pessoal"],"multipla":false}]}
   ```
   De 1 a 4 perguntas por rodada, só as independentes entre si; cada uma com 2 a 4 opções curtas (a pergunta de prints do item 10 é a exceção), no jeito de falar da seção "Como falar com a pessoa". A pessoa sempre pode escrever outra resposta, então não crie a opção "Outro". `multipla: true` quando mais de uma opção pode valer. Antes de parar, grave o `estado.json` em dia: a próxima execução pode começar do zero e seguir dele. As respostas chegam em `respostas.json` (`{"pular": false, "respostas":[{"id":"…","escolhas":["…"],"outro":"texto livre ou null"}]}`; `outro` é a resposta escrita e prevalece; a pergunta de prints responde em `prints`, item 10) e o histórico de todas as rodadas em `conversa.jsonl` (uma linha por rodada, com `perguntas` e `respostas`). Leia os dois no começo de toda execução e **nunca pergunte de novo** o que já está lá. A pasta `logs/` é diagnóstico do app: não leia nem use como histórico (depois de "Refazer do zero" ela guarda rodadas descartadas). `{"pular": true}` = decida pelo seu julgamento, sem inventar (regra 2).
4. **Fase 0 só confere:** `mcp__Wiki_Auster__list_collections` e `pops-cli py ambiente` (o `curl` em `faltando` não conta: o download é pelo `pops-cli baixar`). Faltando algo (ferramenta da wiki, login, Python, LibreOffice), grave `result.json` com `fase: "erro-ambiente"` e uma `mensagem` simples do que falta, e pare. **Não instale nada**, não rode `claude mcp add` nem `winget` e não oriente login: quem instala é o app. Wiki fora do ar ou sem rede: `fase: "erro"`, pedindo para conferir a rede ou a VPN.
5. **Comandos:** `pops-cli py <script> <args>` no lugar de `<PY> "<SKILL>\scripts\<script>.py"` (ex.: `pops-cli py pop_md validar pop.md`) e `pops-cli baixar <url> <arquivo>` no lugar do `curl.exe` (ex.: `pops-cli baixar "<url>" material\internet-1.html`). O `size` do `create_attachment` (PDF ou imagem) vem de `pops-cli tamanho <arquivo>` (imprime só os bytes), nunca do `Get-Item`. Tarja num print só por `pops-cli tarjar <print> "<x,y,w,h>" ["<x,y,w,h>" …]` (item 14; a área vai sempre entre aspas): grava uma cópia tarjada em `crops/u###.png` e imprime o caminho dela na primeira linha (e o tamanho do print na segunda); nunca tarje nem edite imagem com outro comando (Python, PowerShell: a permissão recusa). Sem o prefixo `[Console]::OutputEncoding`. Um comando simples por chamada (sem `;`, `|`, `&&` nem redirecionamento: a permissão recusa). Caminhos relativos à pasta atual.
6. **Fim de toda execução sem perguntas:** grave `result.json` (por último, depois do `estado.json`):
   ```json
   {"fase": "rascunho|publicado|edicao-pronta|aplicado|erro-ambiente|erro", "doc_id": null, "url": null,
    "codigo": null, "titulo": null, "departamento": null, "pdf": null, "mensagem": null}
   ```
   Campo desconhecido fica `null`. `url` é absoluta (`https://wiki.auster.local/…`); `titulo` é o nome sem código, como no `estado.json`; `pdf` é o nome do PDF na pasta atual. `mensagem` é para a pessoa: o resumo do que foi feito ou, em erro, o que houve e o próximo passo, em frase simples. Se não fez algo que ela pediu (um ajuste, um print), a `mensagem` diz isso em uma frase simples, com o motivo. Nunca põe caminho de arquivo nem cita `/criar-pop`: o app mostra o PDF e oferece "Tentar de novo". Toda parada da conversa por problema (sem permissão de edição, departamento sem collection, PDF acima do limite, envio do PDF que falhou) termina com `fase: "erro"`; o `estado.json` fica salvo. Sem permissão de edição (`create_document`/`update_document` recusado), a `mensagem` é exatamente: "Você não tem permissão para editar esse POP na wiki. Peça à TI acesso de edição ao departamento."
7. **Ações:**
   - `criar`: (material: o material é o procedimento a converter para o padrão; a entrevista da Fase 3 só pergunta o que faltar) Fases 3 a 5 até o rascunho criado e o PDF gerado (Fase 5, passo 7), com a pergunta do item 11 se houver prints → `fase: "rascunho"`, com o resumo da Fase 5, passo 8, na `mensagem`. Se na Fase 4 ela preferir atualizar uma página que já existe, termine com `fase: "erro"`, o `doc_id`, a `url`, o `codigo` e o `titulo` dessa página e a `mensagem` "Você escolheu atualizar a página que já existe. Use o botão abaixo para atualizá-la com esta mesma gravação." (na sessão de material, "com este mesmo material"). O app passa a sessão para `editar` com essa página; não peça para gravar nem enviar o material de novo. Na pergunta de duplicidade, a opção é "Atualizar a página que já existe com esta gravação" (na sessão de material, "com este material").
   - `editar`: com `alvo_id` no `session.json`, a página é essa: `fetch` dela direto, sem perguntar qual é; só pergunte (como abaixo) se o `fetch` falhar ou se o título não bater com a `alvo`. Sem `alvo_id`, localize a página pela `alvo` (Modo edição, passo 1, sempre perguntando qual é, com título e departamento nas opções). Depois leia (passos 2 a 4) e aplique conforme `escopo`, no lugar do passo 5. `null` (sessão de material): aplique `o_que_mudou` no POP usando os arquivos como referência e mude só o que o texto pede. `inteiro` (gravação, ou material vindo da conversão de uma criação): reescreva a DESCRIÇÃO a partir da gravação ou do material e mantenha a tabela e as outras seções, perguntando só o que ela ou ele mudar nelas (ex.: um sistema novo em MATERIAIS). `parte` (gravação): encaixe o trecho gravado no POP usando `o_que_mudou`, perguntando onde quando não ficar claro. Prepare localmente (passo 6, sem tocar na página), com a pergunta do item 11 se houver prints → `fase: "edicao-pronta"`, com o resumo do que muda na `mensagem`.
   - `ajustar`: aplique o último pedido de `ajustes.jsonl` (a última linha; `texto` é o pedido; troca ou remoção de print segue o item 13). `modo: criar` no `estado.json` → Fase 5, passo 9, uma vez → `fase: "rascunho"`. `modo: editar` → Modo edição, passo 6 → `fase: "edicao-pronta"`.
   - `publicar`: é o "ok" explícito; Fase 6 → `fase: "publicado"`.
   - `aplicar`: é o "ok" explícito; Modo edição, passo 7 → `fase: "aplicado"`. Gere sempre o PDF de novo (`pops-cli py gerar_pdf …`, Fase 5, passo 7) antes de anexar.
   - Em `publicar` ou `aplicar`, se ela escolher levar para o POP mudanças feitas direto na wiki, o texto mudou depois do "ok": incorpore, gere o PDF de novo e termine sem publicar nem aplicar (`fase: "rascunho"` com o rascunho atualizado como na Fase 5, passo 9, ou `fase: "edicao-pronta"` sem tocar na página), dizendo na `mensagem` o que entrou. O novo "ok" é ela publicar ou aplicar de novo.
8. **Refazer do zero:** com `doc_id` no `estado.json` e sem `pop.md`, o app apagou o trabalho para refazer. Refaça a ação a partir da gravação ou do material, reaproveitando do `estado.json` a página já escolhida (`doc_id`, código, collection, página de processo): na criação, reescreva o rascunho no mesmo `doc_id` com `update_document(editMode="replace")`, com a conferência de mudanças na wiki antes; **nunca** crie página nova.
9. **As regras que não se quebram valem inteiras:** nunca publicar nem aplicar sem o "ok" (só as ações `publicar` e `aplicar` são o "ok"; `criar`, `editar` e `ajustar` nunca publicam nem mudam página publicada; exceção: a página de processo nova da Fase 4, com o "sim" da pessoa numa rodada de perguntas); nada sensível no texto, nas imagens ou no PDF; nunca `publish=false` em página publicada; linha do PDF só depois de HTTP 204; conferir mudança feita direto na wiki antes de todo `replace`; nunca apagar nada na wiki.
10. **Prints por passo:** se a pessoa quiser prints no POP, mande uma rodada só com uma pergunta `{"id":"prints","tipo":"prints","pergunta":"Escolha o print de cada passo","passos":[{"n":3,"texto":"Clicar em **Gravar**","opcoes":["crops/c004.png","shots/00031200.png"]}],"opcoes":[]}` com os passos da DESCRIÇÃO que têm print na gravação (recorte do candidato e, se houver, o print de contexto; até 4). Na sessão de material, as opções de cada passo vêm de `crops/m###.png` (os `prints` do `material.json`), até 4 por passo. `n` é o número do passo na DESCRIÇÃO já escrita no `pop.md` e `texto` é o passo como está lá; de 1 a 40 passos, cada opção um arquivo de `crops/` ou `shots/`. A resposta vem em `respostas.json` → `prints` (`[{"n":3,"imagem":"crops/c004.png"},{"n":5,"imagem":null}]`: n → imagem ou nulo, nulo = passo sem print). Use exatamente essas imagens, nos passos indicados, como subnível do passo (regra de imagens do `padrao-pop.md`), referenciadas no lugar. A conferência de dado sensível da regra de imagens continua: print escolhido com dado sensível vira uma rodada (outra opção do passo, sem print ou "Cobrir o dado sensível com uma tarja", item 14).
11. **Pergunta no fim:** com prints no POP, antes de terminar o `criar`/`editar` (rascunho pronto), faça uma rodada: "Algum print precisa de ajuste antes de publicar?" com as opções "Está tudo certo" e "Vou ajustar no app". Com "Vou ajustar no app", termine normalmente (`rascunho`/`edicao-pronta`) — o ajuste chega depois por `ajustar`.
12. **Passo importante:** linha do `registro.md` cujas marcas entre colchetes incluem `importante` (ex.: `[importante]`, `[importante, ruído]`, `[importante, sem mudança na tela]`) vira passo que nunca é omitido nem fundido com outro, mesmo que também esteja marcada como `ruído` ou `sem mudança na tela`, e ganha destaque: um `Obs.:` no passo (quando há o que observar na gravação ou nas respostas) ou um item em RECOMENDAÇÕES; se não ficar claro o porquê, pergunte numa rodada.
13. **Ajuste de prints:** pedido de `ajustar` do tipo "Troque a imagem do passo N para crops/u001.png" / "Coloque a imagem crops/u001.png no passo N." (passo que ainda não tem imagem: entra como subnível do passo, regra de imagens do `padrao-pop.md`) / "Remova a imagem do passo N" é aplicado literalmente no `pop.md` e regenera o PDF. A conferência de dado sensível da regra de imagens (`padrao-pop.md`, seção Imagens, regra 1) continua valendo, inclusive para `shots/` (tela inteira): print com dado sensível vira uma rodada de perguntas (outro print, sem print ou "Cobrir o dado sensível com uma tarja") e não vai para a wiki sem tarja. Se o próprio pedido já diz para cobrir o dado sensível, siga o item 14 sem perguntar. As imagens novas sobem como anexo (regras de anexo e de `pops-cli tamanho` já existentes) só quando a página é escrita: em `criar`, no `ajustar` (Fase 5, passo 9); em `editar`, só no `aplicar` (Modo edição, passo 7), nunca no `ajustar`.
14. **Tarja de dado sensível:** quando a pessoa escolhe "Cobrir o dado sensível com uma tarja" ou pede para cobrir o dado (na resposta escrita ou num ajuste), isso substitui, só no modo app, o "Não tarje nem recorte automaticamente" do `padrao-pop.md`:
    a. Leia o print (Read) e localize cada área com dado sensível **em fração da imagem**: `x,y,w,h` com números de 0 a 1 com ponto (`x` e `w` em fração da largura, `y` e `h` da altura, origem no canto de cima à esquerda). Não use pixels: o Read pode mostrar o print reduzido e os pixels que você vê não são os do arquivo. Deixe folga em volta do dado (cerca de 0.01 a mais de cada lado).
    b. `pops-cli tarjar <print> "<x,y,w,h>" ["<x,y,w,h>" …]` (ex.: `pops-cli tarjar shots/00031200.png "0.21,0.20,0.40,0.03"`). **A área vai sempre entre aspas**: sem elas o PowerShell lê os números como lista, tira o ponto (`0.0` vira `0`) e a tarja sai no lugar errado. A origem fica intacta; a primeira linha da saída é o caminho da cópia (`crops/u###.png`) e a segunda, o tamanho do print (`tamanho: 1920x1080`).
    c. **Leia a cópia (Read) e confira** que nenhum dado sensível ficou visível e que a tela ainda se entende. Sobrou dado → tarje de novo a partir do print original, com área maior, e confira de novo.
    d. Conferido → use a cópia no `pop.md` (nunca o original). Não conseguiu tarjar ou conferir → não ponha o print: faça uma rodada de perguntas de novo (outro print ou sem print), em vez de publicar com dúvida.
