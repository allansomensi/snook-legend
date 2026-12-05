# Diário da divulgação

Cada ação de divulgação do Snook Legend e os números de cada semana, em
ordem de data. O estado atual (lojas, contas, regras) está em
[MARKETING.md](MARKETING.md); o plano em andamento, em
[MARKETING-PLAN.md](MARKETING-PLAN.md).

## Como registrar

- **Uma ação**: uma linha no fim de "Entradas", sob o dia (`### AAAA-MM-DD`):
  o que foi feito, onde, o endereço do post ou da página e, quando houver, o
  resultado. Uma conta ou uma listagem nova também entra na tabela de
  [MARKETING.md](MARKETING.md).
- **Os números**: uma linha nova em "Números por data", uma vez por semana
  (segunda-feira) e sempre que algo saltar. Nunca apague uma linha antiga: é
  a comparação que mostra o que funcionou.
- **O teste fechado da Play**: cada coisa que um testador disse, e o que
  mudou no jogo por causa disso, vai para a tabela do teste. O Play Console
  pergunta exatamente isso no pedido de acesso à produção.
- Este repositório é público: testador e jogador entram sem nome e sem
  e-mail ("testador 3", "um jogador pela Store").

## Números por data

Informados pelo dono, salvo quando a célula diz outra origem. Vazio é "não
medido nesse dia".

| Data | Jogadores (contas) | Jogaram nos últimos 7 dias (portal) | Testadores inscritos na Play | Microsoft Store | itch.io | Instagram | Outras redes | GitHub |
|---|---|---|---|---|---|---|---|---|
| 2026-12-02 | cerca de 20 | | 4 | 6 dos jogadores vieram da Store | 4 downloads, 60 impressões | 2 Reels: 153 e 260 visualizações (o segundo nas primeiras 4 horas) | Bluesky: 2 seguidores. X e Threads: nenhum | 1 estrela (API do GitHub) |
| 2026-12-05 | 30 | | 5 | | | | | |

## Teste fechado da Play: o que os testadores disseram e o que mudou

Aberto em 01/12/2026. O pedido de acesso à produção só pode ser feito no dia
em que 12 testadores completarem 14 dias seguidos inscritos.

| Data | Quem | O que disse, ou o que falhou | O que mudou no jogo (versão) |
|---|---|---|---|
| 2026-12-02 | Um testador | Não achava como sair do jogo no celular | Sair no menu principal do celular, que fecha o jogo e o tira dos apps recentes (0.14.3) |

## Entradas

### Antes de 2026-12-01 (datas exatas não anotadas)

- Jogo publicado na Microsoft Store, em 27 línguas, com classificação Livre
  (as compras com dinheiro ficaram desligadas para isso).
- Jogo publicado no itch.io e no IndieDB, listado no AlternativeTo como
  alternativa aos principais jogos de sinuca, e lançado no Product Hunt.
- Site snooklegend.app no ar, em inglês, português e espanhol.
- Contas criadas: Bluesky, X, Instagram, Facebook e Threads.
- Post de lançamento no Bluesky e no X, em inglês.
- Um Reel com um trecho curto de jogo no Instagram, repetido no Facebook e
  no Threads, em português: 153 visualizações no Instagram.
- Divulgação em todos os grupos de sinuca do Facebook encontrados. A maioria
  dos posts ficou esperando a aprovação dos administradores.
- Reddit e Lemmy: conta criada, um post de divulgação, conta banida por
  denúncia de spam.
- 26/11/2026: `tools/video.py` passa a gerar o vídeo promocional
  (horizontal e quadrado; no mesmo dia, vertical e em pt-BR).

### 2026-12-01

- Teste fechado do Android aberto na Play, com 4 testadores.
- Página `/android` no site, com os três passos para entrar no teste; o
  aviso da página inicial para quem chega de um celular Android aponta para
  ela.
- Versão 0.14.2 publicada.

### 2026-12-02

- Trailer publicado no Bluesky e no X (inglês) e no Instagram, no Facebook e
  no Threads (português). No Instagram, 260 visualizações nas primeiras
  4 horas.
- Documentação de marketing criada (`MARKETING.md`, este diário e o plano de
  03 a 16/12/2026).
- O dono confirmou que o grupo dos testadores já aceita qualquer pessoa, sem
  aprovação.
- Textos dos posts do plano escritos (`MARKETING-POSTS.md`). Os posts em
  português passam a usar `snooklegend.app/pt/android`, porque
  `snooklegend.app/android` abre em inglês.
- Conta do jogo criada no TikTok: `@snooklegend`.
- O dono decidiu não usar o Kwai: saiu do plano e dos textos dos posts.
- Canal do jogo criado no YouTube: `@snooklegend`, com o ícone da Play como
  foto, um banner feito de `store-art/hero-3840x2160.png` com a marca,
  descrição em português e em inglês e os links do site, das lojas e das
  redes. O dono não fez a verificação dos recursos avançados (pede documento
  ou vídeo do rosto): os links das descrições ficam sem clique até o canal
  ganhar histórico.
- Trailer oficial em inglês publicado no canal
  (<https://www.youtube.com/watch?v=Sq6uW8HwoX4>), sem tela final nem cards.
  É o vídeo das lojas: o cartão final cita Windows, macOS, Linux e Android.
- Versão 0.14.3 publicada: links nos chats (o site do jogo em todos; outros
  sites só nas mensagens privadas entre amigos maiores de idade, com uma
  pergunta antes de abrir), Sair no menu principal do celular (veio de um
  testador que não achava como sair) e a bolinha de ausente também no
  perfil.
- Jogo enviado ao Flathub (<https://github.com/flathub/flathub/pull/11463>),
  com o manifesto e o texto do envio feitos pelo dono. Compilado e testado
  no WSL, onde o `flathub-build` só funciona com `--disable-rofiles-fuse`
  (sem isso a etapa final não acha o executável e a composição do AppStream
  é pulada). O robô do envio apontou que o histórico público tem 22 dias e
  o Flathub pede dois meses: a retomar por volta de 10/01/2027.

### 2026-12-04

- Versão 0.14.4 publicada: doze ligas pelo maior rating que o jogador já
  teve (de Novato a Lenda), cada uma com emblema, prêmio na primeira vez e
  uma cerimônia; o fim da partida valendo rating mostra o quanto subiu, e o
  perfil tem o Caminho das Ligas. O que cada nível dá virou surpresa. Uma
  rodada de correções de segurança e estabilidade. No Android, o `.aab`
  fica como artefato do workflow para o dono enviar ao teste fechado à mão.
- Versão 0.14.5 publicada: o chat do salão não se apaga mais quando o
  servidor é atualizado (mostra as últimas 200 mensagens e guarda um mês),
  e quem vira VIP é anunciado no salão. Correções no perfil (a reação
  clicada abre a certa, as conquistas ocupam a largura toda, o perfil dos
  outros mostra a liga atual), no contra o relógio (desistir encerra a
  tentativa) e nas bandeiras (o nome do país ao passar o mouse). O
  "Ambiente escuro" vem desligado para quem começa. No portal da equipe, o
  nível dos jogadores e um portal que não pesa no servidor do jogo.

### 2026-12-05

- Site atualizado (snooklegend.app, as três línguas): capturas novas, tiradas
  da versão 0.14.5 (partidas em andamento, o salão, o ranking com as ligas,
  o caminho das ligas, os torneios); uma seção das doze ligas com os
  emblemas e a cerimônia; os números do topo corrigidos (74 conquistas, 12
  ligas); e o teste no Android em destaque no computador também (uma linha
  sob os botões de download, uma seção com o jogo num celular, "Android" no
  menu, e uma pergunta no FAQ).
- O trailer oficial nas lojas: o endereço do YouTube como vídeo da
  listagem da Play e da página do itch.io, e o arquivo do trailer enviado
  na Microsoft Store (Partner Center). Com o YouTube, o Instagram, o
  Facebook, o Threads, o Bluesky e o X, de 02/12, o trailer está em todas as
  lojas e redes do jogo; no TikTok, a confirmar.
- Mensagem privada pelo portal a cada um dos 30 jogadores, convidando para
  o teste no Android, e a mesma chamada fixada no Mural do salão.
- Testadores inscritos na Play: 5 (de 4 em 02/12). Faltam 7 para os 12.
- O dono decidiu pagar US$ 15 ao Testers Community por testadores pagos (o
  número que o plano dá e o valor em reais: a preencher). O serviço diz que
  devolve o dinheiro se a Play recusar a produção depois do teste.
- Snook Legend enviado ao Testers Community, plano Starter (15 a 25
  testadores, conforme o plano), em teste por 16 dias (dia 0 em 05/12). Os
  testadores deles entram pelo grupo `testers-community@googlegroups.com`,
  acrescentado ao teste fechado ao lado do grupo do jogo; a mudança passa
  pela revisão da Play. As notas para eles: sem login contra o computador,
  conta grátis para o online, abrir o jogo a cada um ou dois dias. A conta
  de revisão do jogo não foi dada a eles: fica para o Acesso ao app, no
  Play Console.
- No Play Console: o grupo do Testers Community acrescentado ao teste
  fechado e a versão 0.14.6 enviada à mesma faixa, os dois mandados para a
  revisão da Play. É a primeira das duas ou três versões que o teste pede.
- Online no dia, pelo dono: um ou dois jogadores o dia inteiro, e a copa
  das 20h deve ficar vazia (com menos de dois inscritos o servidor a
  cancela sozinho).
- A chamada do teste no Android saiu do Mural: com os testadores pagos, ela
  deixou de ser a prioridade.
- Um vídeo 1 feito pelo próprio jogo (posição e tacada encenadas, câmera de
  transmissão) foi descartado pelo dono: não ficou bom. Os vídeos voltam a
  ser gravados de partidas de verdade.
- Versão 0.14.6 publicada: o Backspace dos chats volta a apagar uma letra
  só, no celular o dedo escolhe a caçapa da 8, a tela cheia no Windows com
  tela ampliada não fica mais com zoom, e uma rodada de correções no jogo,
  no salão e na loja.
