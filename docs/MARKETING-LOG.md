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
| 2026-12-15 | 41 contas; chegam uma ou duas por semana, e quase nunca há alguém online | | | | | Trailer: 334 visualizações. Nenhum seguidor | TikTok (só o trailer): 306 visualizações, 2 curtidas, 1 comentário. YouTube: o trailer com 42 visualizações e 1 curtida, um Short com 90 visualizações e 1 curtida, 1 inscrito | |

## Teste fechado da Play: o que os testadores disseram e o que mudou

Aberto em 01/12/2026. O pedido de acesso à produção só pode ser feito no dia
em que 12 testadores completarem 14 dias seguidos inscritos.

| Data | Quem | O que disse, ou o que falhou | O que mudou no jogo (versão) |
|---|---|---|---|
| 2026-12-02 | Um testador da família do dono | Achava complicado sair do jogo no celular (a tela cheia esconde as barras do sistema; Voltar só leva à tela inicial) | Sair no menu principal do celular (0.14.3) |
| 2026-12-05 | Testers Community (serviço pago) | Entram 15 testadores: o teste de 16 dias deles começa nesse dia | |
| 2026-12-11 | Testers Community, relatório de feedback | Nenhuma falha nem defeito nos aparelhos testados (o Android vitals também está sem falhas, segundo o dono em 11/12/2026). Sugestões: um tour para quem começa, a descrição da loja com mais palavras-chave, "Avaliar" e "Compartilhar" nas configurações, um jeito de mandar sugestões de dentro do jogo. O tour e a descrição em 27 línguas já existiam (o tour ficou maior na 0.14.7) | Configurações → Jogo → "Snook Legend": avaliar na loja, compartilhar (a folha de compartilhamento do Android), enviar sugestões por e-mail ao suporte (0.14.8) |
| 2026-12-21 | O dono | Os 14 dias de teste se completaram e o pedido de acesso à produção foi enviado e aprovado | Lançamento em produção na Play |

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

- Teste fechado do Android aberto na Play, com 4 testadores. A primeira
  versão na faixa do teste foi a 0.14.1 (código 140199), às 12:19. Os
  testadores próprios eram 5 (informado pelo dono em 11/12/2026): a conta do
  dono, família, um colega de trabalho e um amigo da família.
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

- 15 testadores do Testers Community (serviço pago) entram no teste
  fechado da Play, num programa de 16 dias.
- Site atualizado (snooklegend.app, as três línguas): capturas novas, tiradas
  da versão 0.14.5 (partidas em andamento, o salão, o ranking com as ligas,
  o caminho das ligas, os torneios); uma seção das doze ligas com os
  emblemas e a cerimônia; os números do topo corrigidos (74 conquistas, 12
  ligas); e o teste no Android em destaque no computador também (uma linha
  sob os botões de download, uma seção com o jogo num celular, "Android" no
  menu, e uma pergunta no FAQ).

### 2026-12-09

- Versão 0.14.7: seis treinos novos (um salto, três massés, um de três
  tabelas, duas bolas numa tacada), 30 ao todo, e a Perfeccionista dá o
  emoji 🤓; quatro conquistas secretas novas e um nome para cada reação. Os
  textos das lojas (`store-listing/` e `store-listing/play/`, 27 línguas)
  passaram de 24 para 30 treinos; a Microsoft Store recebe pelo workflow, a
  Play o dono copia à mão.

### 2026-12-11

- Versão 0.14.8: a seção "Snook Legend" em Configurações → Jogo (avaliar na
  loja, compartilhar, enviar sugestões ao suporte), pedida no relatório da
  Testers Community, e o Android mais leve (esquentava e gastava bateria,
  como o Escova15). A Microsoft Store recebe pelo workflow; o `.aab` sai nos
  artefatos do workflow Android, e o dono o envia à Play à mão.

### 2026-12-15

- Números informados pelo dono (tabela acima): 41 contas no jogo, uma ou
  duas novas por semana, quase nunca alguém online.
- Nenhum dos doze vídeos curtos do plano de 03 a 16/12 foi publicado. Nas
  redes de vídeo continua só o que saiu em 02/12.
- O que faltava anotar de 02/12 (informado pelo dono hoje): além do
  Instagram, do Facebook e do Threads, o trailer saiu também no TikTok, e o
  YouTube recebeu, além do trailer oficial, um Short: o mesmo vídeo do
  TikTok, em inglês. O trailer entrou na
  página da Microsoft Store como o vídeo do jogo.
- O único comentário no TikTok diz "nome". O dono decidiu não responder: o
  nome do jogo aparece várias vezes no trailer, é o nome da conta e está na
  legenda e no comentário fixado.

### 2026-12-18

- Vídeo-aula "efeitos na bola branca" pronto, ainda não publicado: 79 s,
  vertical (1080×1920), em português, com legendas, música e os sons do
  jogo, sem narração. Traz a puxada, a seguida, a bola parada e o efeito
  lateral. Cada um dos três primeiros é explicado num desenho de lado, em
  câmera lenta (onde o taco toca, como a bola gira no caminho e o que o giro
  faz depois da batida), e em seguida mostrado numa tacada gravada no
  próprio jogo; no fim, como fazer no jogo e os treinos. Feito por
  `tools/lesson.py`, sem ninguém jogar nem gravar nada. Os textos de cada
  rede estão em [MARKETING-POSTS.md](MARKETING-POSTS.md), "Vídeo-aula:
  efeitos na bola branca".
- O que as duas primeiras versões ensinaram (recusadas no mesmo dia): voz
  sintética não passa. A Kokoro (`pm_alex`) soa portuguesa de Portugal; a
  Supertonic 3, a melhor das de código aberto para o português, também
  ficou ruim. E frases curtas, uma por corte, não deixam entender o porquê.
  Ficou assim: legendas em frases inteiras, no tempo de leitura, o desenho
  de lado antes de cada tacada, e uma música composta pelo script para o
  vídeo (bateria, baixo, piano elétrico, marimba e vibrafone, tocados por
  um banco de sons de licença livre), que acompanha os cortes e marca o que
  entra na tela. Narração, só se alguém gravar a própria voz.

### 2026-12-21

- **Snook Legend lançado em produção na Google Play** (informado pelo dono
  hoje), depois dos 14 dias do teste fechado aberto em 01/12/2026 e do
  pedido de acesso à produção:
  <https://play.google.com/store/apps/details?id=app.snooklegend>.

### 2026-12-22

- Site atualizado (snooklegend.app, as três línguas) para o lançamento na
  Play: no Android, os botões de download levam ao Google Play; um cartão
  "No Android" na seção de download; o FAQ, os textos e os dados
  estruturados não falam mais em teste fechado
  ([PR 5 do site](https://github.com/allansomensi/snooklegend.app/pull/5)).
- Os textos de divulgação deixaram de falar em teste fechado: os endereços,
  as legendas, a cartela dos vídeos e as respostas prontas de
  [MARKETING-POSTS.md](MARKETING-POSTS.md) apontam para a Play; o plano de
  03 a 16/12 ficou marcado como encerrado.

### 2026-12-31

- Versão 0.15.0: a primeira partida na hora, a IA enquanto a fila procura
  alguém, 90 tacos, 10 mesas e 30 salões novos, respostas na caixa de
  entrada, a câmera que mostra a tacada inteira e uma revisão de segurança.
  A Microsoft Store recebe pelo workflow, com as novidades em 27 línguas; o
  `.aab` sai nos artefatos do workflow Android, e o dono o envia à Play à mão.
