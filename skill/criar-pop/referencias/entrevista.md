# Entrevista (Fase 3)

Objetivo: chegar a um fluxo **sem pontas soltas**, só com o que a pessoa disse ou o material mostra.

## Como conduzir

- Sem material: comece pedindo que a pessoa descreva o processo com as palavras dela, do começo ao fim ("Me conta como você faz esse processo, do primeiro ao último passo, do jeito que você explicaria para alguém novo na equipe.").
- Com material: pergunte só o indispensável.
- **Uma pergunta por vez**, curta, em linguagem do dia a dia. Espere a resposta.
- Quando ajudar, ofereça opções ("É feito todo mês, toda semana ou quando o cliente pede?").
- Repita com suas palavras o trecho que ficou confuso e peça confirmação, em vez de supor.
- A pessoa não sabe a resposta → registre como dúvida e pergunte quem saberia; não invente. Se a lacuna impedir o passo, combine com ela deixar o POP em rascunho até descobrir.
- Ao fim, resuma o fluxo inteiro em passos numerados e peça um "está certo" antes de escrever o POP.

## Pontas soltas a fechar

Percorra o fluxo procurando:

| Ponta solta | Exemplo de pergunta |
|---|---|
| Decisão "se sim / se não" sem desfecho num dos lados | "E quando a empresa **não** tem Fator R, o que você faz?" |
| Passo sem sistema (onde é feito) | "Esse lançamento você faz em qual sistema ou site?" |
| Passo sem quem executa (quando muda de pessoa) | "Quem faz essa conferência: você ou outra pessoa?" |
| Entrada sem origem | "De onde vem essa planilha? Quem manda e por onde?" |
| Saída sem destino | "Depois de gerar a guia, para quem ela vai e por onde (Digisac, e-mail…)?" |
| Prazo, periodicidade ou competência faltando | "Até que dia do mês isso precisa estar pronto?" |
| Processo sem "Fim do processo" (não fica claro quando termina) | "Qual é a última coisa que você faz para dar o processo por encerrado?" |
| Etapas em ordem impossível (usa algo antes de gerar) | "Você comentou que envia o recibo antes de transmitir. O recibo já existe nesse momento?" |
| Nome de tela, botão ou menu vago | "Qual é o nome exato do botão/menu que você clica?" (ou peça um print) |
| Mais de uma ação num passo só | Separe em passos; confirme a ordem se não estiver clara. |

## Campos da tabela a confirmar

Todo POP tem estes campos. Os que não apareceram no material ou na conversa: pergunte, ou proponha um valor e peça confirmação.

| Campo | Obrigatório | Como perguntar / propor |
|---|---|---|
| Código | sim | Vem da Fase 4 (`codigos.py`); não pergunte aqui. |
| Cargo responsável | sim | "Quem costuma fazer esse processo: assistente, analista, coordenador…?" |
| Periodicidade | sim | Mensal, Trimestral, Anual, Diária, Semanal, Eventual (quando acontece)… |
| Competência | sim | A que período o trabalho se refere (ex.: "Mês anterior", "Mês atual", "Ano anterior"). Se não se aplica, proponha "Não se aplica". |
| Regime tributário | sim | Simples Nacional, Lucro Presumido, Lucro Real, Todos… Se o processo não depende do regime, proponha "Todos" ou "Não se aplica" e confirme. |
| Complexidade | sim | Baixa, Média ou Alta: proponha pelo número de passos e decisões e confirme. |
| Prazos | não | Início, Meta e Legal, se existirem ("Início: dia 1; Meta: dia 10; Legal: dia 20"). Se não houver prazo, a linha não entra. |

Também confirme, se não ficou claro:
- **Objetivo** em uma frase (vai no OBJETIVO e na citação do topo).
- **Sistemas e materiais** usados (MATERIAIS E SISTEMAS NECESSÁRIOS).
- **Documentos gerados** (DOCUMENTOS GERADOS).
- **Recomendações**: "Tem alguma dica ou cuidado que você daria para quem vai fazer isso pela primeira vez?" (RECOMENDAÇÕES / OBSERVAÇÕES DO PROCEDIMENTO).
- **Prints no POP**: "Quer que os prints apareçam no POP, ao lado dos passos, ou eles serviram só para eu entender?" (padrão: não).
