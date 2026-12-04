---
version: 1
slug: "crates-app-ui-index-html"
primary_target: "crates/app/ui/index.html"
related_targets: ["crates/app/ui/style.css","crates/app/ts/app.ts"]
---

# Tela principal do Pops

Escopo: a janela do app (lista de POPs, POP aberto, registro da gravação, diálogos de perguntas da IA, configurações). Modo: Operate.

Público e tarefa: funcionário de departamento grava o procedimento, responde às perguntas da IA como escolhas, revisa o rascunho e aprova a publicação; ou atualiza um POP publicado com uma gravação nova.

Esboço escolhido: `.impeccable/reference/fc-ambar.html`.

## Direction contract

THESIS: A gravação é uma listagem de formulário contínuo: cada clique e cada texto digitado vira uma linha zebrada com hora, e o POP se lê ao lado em texto limpo. Recusa o painel SaaS de cartões com vidro e gradiente.

OWN-WORLD: Papel branco, faixas zebradas verde-claras (#e4f0e1) só no registro e nas listas, trilho lateral verde-escuro (#23443a), tinta #1d2a22, borda serrilhada perfurada entre o POP e o registro. Âmbar (#d08a00) é a única tinta ao vivo: gravando, item selecionado, perguntas esperando. Segoe UI Variable para a interface, Cascadia Mono para códigos, horas e eventos. Sem cartões nem sombras: hierarquia por escala do texto e pelas faixas. Código do POP abre cada linha e título.

STORY: O funcionário vê seus POPs com código e situação, entende o que espera por ele, abre o rascunho e confere cada passo contra o que gravou, e aprova.

FIRST VIEWPORT: Trilho verde de 288 px à esquerda (marca, Gravar novo POP, Atualizar um POP publicado, lista zebrada com código, nome e situação). Centro: placa (departamento, periodicidade, cargo), título com código, selo de estado e ações (Pedir ajuste, Abrir na wiki, Aprovar e publicar como primária), citação do objetivo, tabela de campos, descrição numerada. Direita, 452 px: registro da gravação zebrado com hora alinhada à direita e rodapé com contagem.

FORM: Formulário contínuo zebrado, candidato 6 da lista ordenada; seed:4d71b52f7ca58d34. Raises: tinta reservada (mapa de orientação), código como título (catálogo numerado), sem caixas (Metro), tempo à direita em números tabulares (capa de fita). Usuário trocou o vermelho por âmbar e manteve o verde.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
