# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

App desktop Windows em Tauri v2: a interface é HTML/CSS/TS num WebView2, janela redimensionável (1100×700, mínimo 860×560), com bandeja e atalhos globais.

## Users

O próprio funcionário dos departamentos da Auster (Fiscal, Pessoal, Contábil, Legalização, Financeiro): assistentes e analistas que gravam o processo que eles mesmos fazem. Não são técnicos, não usam terminal e documentam no meio do expediente, entre uma tarefa e outra.

## Product Purpose

Pops grava a execução real de um procedimento no Windows (cada clique, em qual programa e onde, o texto digitado e prints de contexto) e gera com Claude Code um POP no padrão obrigatório da Auster, publicado na wiki (Outline). Também atualiza um POP já publicado a partir de uma gravação nova. Sucesso: o funcionário termina com um POP que se lê, não uma sequência de prints, no padrão sem precisar conhecê-lo.

## Positioning

O POP sai da execução real do processo, não de memória nem de entrevista em branco: o funcionário faz o trabalho uma vez e o padrão é aplicado por cima. Os prints servem para a IA entender a tela; o resultado é texto.

## Operating Context

- Processos feitos no Domínio (RemoteApp, onde o Windows não informa o nome dos botões, só pixels), navegadores, portais públicos (e-CAC, gov.br) e planilhas.
- Padrão do POP: código `<PREFIXO>-NN`, tabela de campos (cargo, periodicidade, competência, regime, complexidade, prazos), seções fixas em maiúsculas, passos no imperativo, "Fim do processo.", PDF anexado. Definido pela skill `/criar-pop`.
- A IA faz perguntas (departamento, página de processo, código, campos da tabela, pontas soltas) que aparecem no app como escolhas com opção de resposta livre.
- O POP nasce como rascunho na wiki; o funcionário revisa, pede ajustes e aprova a publicação. POP publicado nunca volta a rascunho.

## Capabilities and Constraints

- Sem áudio: o modo de voz e a transcrição saem.
- Tudo roda no PC do usuário; o Claude Code roda com o login de cada um.
- Texto digitado passa a ser gravado por extenso (decisão do dono do produto).
- Nome do produto: Pops (antes screenManual).

## Brand Commitments

Visual próprio, independente da identidade da Auster. Sem emoji nativo na interface.

## Product Principles

1. Ler antes de ver: o POP é texto claro; imagem só quando ajuda.
2. O padrão é obrigatório e invisível: o funcionário não precisa conhecê-lo para cumpri-lo.
3. Nada é inventado: o que a gravação e a pessoa não deram, a IA pergunta.
4. Nada vai para a wiki sem o "ok" de quem gravou.

## Accessibility & Inclusion

Usuários não técnicos: linguagem simples em português do Brasil, sem jargão técnico, erros viram frase e próximo passo.
