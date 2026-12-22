# Divulgação (marketing)

Onde o Snook Legend está publicado, que contas ele tem, o que já foi feito
para divulgá-lo e as regras que a divulgação segue. Quem for sugerir ou
executar uma ação de marketing, pessoa ou assistente de IA, começa por aqui.

| Arquivo | O que tem | Como muda |
|---|---|---|
| `docs/MARKETING.md` (este) | O estado: lojas, contas, site, materiais, regras e o que já se aprendeu | Editado no lugar; todo número leva a data |
| [`docs/MARKETING-LOG.md`](MARKETING-LOG.md) | O diário: cada ação de divulgação e os números de cada semana | Só recebe entradas novas, no fim |
| [`docs/MARKETING-PLAN.md`](MARKETING-PLAN.md) | O plano em andamento (03 a 16/12/2026) e o que vem depois dele | Trocado quando um plano novo começa; o antigo vira um resumo no diário |
| [`docs/MARKETING-POSTS.md`](MARKETING-POSTS.md) | O texto de cada post do plano, rede por rede, as bios, o comentário fixado e as respostas prontas | Trocado junto com o plano; o que for publicado diferente do texto vai para o diário |

Este repositório e o do site são públicos: **nada de senhas, tokens, e-mails
de testadores ou dados de jogadores** em nenhum desses arquivos.

## Resumo em 02/12/2026

Os números desta página foram informados pelo Allan (o dono do jogo) em
02/12/2026, salvo quando a linha diz outra origem.

- O jogo é público desde novembro de 2026: a primeira versão saiu no GitHub
  em 12/11/2026, e a atual é a 0.14.5, de 04/12/2026.
- Tem cerca de **20 jogadores**. A maior origem conhecida é a Microsoft
  Store: 6 dos 20.
- No computador (Windows, macOS, Linux) o jogo está publicado. No Android
  ele está **em produção na Play desde 21/12/2026**, depois do teste
  fechado aberto em 01/12/2026, com 5 testadores próprios (a conta do dono,
  família e amigos) e, desde 05/12/2026, mais 15 de um serviço pago
  (Testers Community) ([ANDROID.md](ANDROID.md), passo 5).
- As contas nas redes existem, mas quase sem seguidores. Tudo o que se
  publicou até agora foram anúncios de lançamento e o trailer.
- Duas contas, no Reddit e no Lemmy, foram banidas por spam depois do
  primeiro post.

## Regras da divulgação

Definidas pelo dono em 02/12/2026. Valem para qualquer plano:

1. **Sem rosto.** Nenhum vídeo ou foto mostra o desenvolvedor. O conteúdo é
   o jogo.
2. **Sem as redes pessoais do desenvolvedor.** Tudo sai das contas do jogo.
3. **Do zero.** O público é construído pelas contas do jogo, sem depender de
   audiência que já exista em outro lugar.
4. **Pouco dinheiro.** O teto do plano de dezembro é R$ 150 no total.

Cuidados que os banimentos e as regras das plataformas ensinaram:

- Em fórum, grupo ou comunidade, a conta do jogo nunca estreia com um link
  do jogo. Primeiro participa; divulga só onde a regra do lugar permite, e
  do jeito que ela pede.
- Conta banida não é trocada por outra: o caminho é o recurso da própria
  plataforma. Criar conta nova para voltar a um lugar que baniu é burlar o
  banimento, e costuma derrubar as duas.
- Nada de comprar seguidores, visualizações ou avaliações, nem de pedir
  avaliação em troca de prêmio.
- Nada de nome ou imagem de jogadores de sinuca conhecidos, nem de marcas de
  outros jogos, como chamariz.
- O manifesto e o envio ao Flathub são escritos à mão: a política do Flathub
  não aceita texto de IA ([flatpak/README.md](../flatpak/README.md)).

## O que o jogo é, em uma frase

- **Português:** sinuca 3D grátis, com física de verdade e a regra
  brasileira, a dos bares, com bolas de penalidade. Computador e celular
  jogam juntos.
- **Inglês:** free 3D eight-ball pool with real physics, online rankings and
  cross-play between PC and Android.

O que ele oferece, pela ordem em que costuma interessar: a **regra brasileira
de bar** ao lado da oficial (WPA), cada uma com rating e ranking; a física
(efeito, puxada, seguida, massé, bola que pula); o online (salão com chat,
"Jogar agora", torneios de 4, 8 ou 16, amigos, partidas diárias); os quinze
adversários de computador com personalidade; o desafio do dia e os 24
treinos; 27 idiomas; cerca de 20 MB, rodando em computador antigo; grátis e
sem caixas de recompensa; código aberto (MIT). Os textos completos, em cada
língua, estão em `store-listing/`.

Três públicos, três conversas:

| Público | Onde está | O que chama a atenção |
|---|---|---|
| Quem joga sinuca no Brasil | No celular: Instagram, Facebook, TikTok, YouTube, WhatsApp | A regra de bar, as jogadas, a discussão sobre o que vale e o que não vale |
| Quem joga sinuca no computador, no mundo | Microsoft Store, itch.io, busca | Física, ranking online, grátis, leve |
| Quem programa, usa Linux ou gosta de código aberto | GitHub, fóruns e boletins de Rust e de jogos livres | Rust, física determinística igual em todas as plataformas, servidor que confere cada tacada, 20 MB |

## Onde o jogo está publicado

| Onde | Endereço | Situação | Números em 02/12/2026 | Observações |
|---|---|---|---|---|
| Microsoft Store (Windows) | <https://apps.microsoft.com/detail/9NZ15BNMZPTG> | Publicado em 27 línguas, classificação Livre | 6 dos cerca de 20 jogadores vieram daqui | As compras com dinheiro estão desligadas de propósito, para manter a classificação Livre ([MSSTORE.md](MSSTORE.md)). Os textos da página estão em `store-listing/` e vão pelo workflow ([STORE-LISTING.md](STORE-LISTING.md)) |
| Google Play (Android) | Página: <https://play.google.com/store/apps/details?id=app.snooklegend> · Teste: <https://play.google.com/apps/testing/app.snooklegend> · Grupo dos testadores: <https://groups.google.com/g/snook-legend-testers> | Em produção desde 21/12/2026 (teste fechado de 01/12/2026 até o lançamento) | 4 testadores (02/12/2026); mais 15 do Testers Community, serviço pago, desde 05/12/2026 | Conta pessoal: a produção exigiu 12 testadores por 14 dias seguidos. O grupo aceita qualquer pessoa, sem aprovação (confirmado pelo dono em 02/12/2026). Listagem em 27 línguas; a padrão é en-US (o passo 1 de [ANDROID.md](ANDROID.md) sugeria pt-BR). Sem compras nesta versão. Textos em `store-listing/play/`, copiados à mão para o Console |
| GitHub Releases | <https://github.com/allansomensi/snook-legend/releases> | Windows (`.msi`, `.zip`), macOS e Linux | Versão 0.14.5 em 04/12/2026 | É daqui que o botão do site baixa ([RELEASING.md](RELEASING.md)) |
| itch.io | <https://allansomensi.itch.io/snook-legend> | Publicado | 4 downloads, 60 impressões | |
| IndieDB | (endereço a preencher) | Publicado | | |
| AlternativeTo | (endereço a preencher) | Listado como alternativa aos principais jogos de sinuca | | |
| Product Hunt | (endereço a preencher) | Lançado, em inglês | | |
| Flathub (Linux) | Envio: <https://github.com/flathub/flathub/pull/11463> | Enviado em 02/12/2026; não publicado | | O manifesto, o envio e as respostas são do dono, à mão ([flatpak/README.md](../flatpak/README.md)). O robô do Flathub pediu prova de pelo menos dois meses de desenvolvimento contínuo: o primeiro commit público é de 10/11/2026, então o requisito só se cumpre por volta de 10/01/2027. O manifesto (versão 0.14.3) compila e passa nos dois verificadores; fica no ramo `snook-legend` do fork `allansomensi/flathub`. O arquivo de verificação do site ainda não tem token |
| Steam | | Não publicado | | A taxa é de US$ 100 por jogo; está no roteiro do README |

Uma loja ou um diretório só entra nesta tabela como publicado depois que o
dono confirmar.

## O site

<https://snooklegend.app> (repositório
[snooklegend.app](https://github.com/allansomensi/snooklegend.app), Next.js,
publicado pela Vercel a cada push em `main`), em inglês (`/`), português
(`/pt/`) e espanhol (`/es/`). Para a divulgação ele faz quatro coisas:

- **É a página do jogo**: o botão baixa o instalador certo para o computador
  do visitante e mostra as outras formas de instalar, a Microsoft Store e o
  itch.io entre elas.
- **É a entrada do teste no Android**: `/android/` (`/pt/android/`,
  `/es/android/`) explica os três passos (entrar no grupo, tornar-se
  testador, instalar pela Play). Curto de propósito, para ser digitado onde
  o link não pode ser tocado. Desde 05/12/2026 a página inicial aponta para
  lá em qualquer tela: uma linha verde ("Novo · Snook Legend no Android: o
  teste está aberto · Quero testar") sob os botões de download, uma seção
  com o jogo num celular logo depois dos números, e "Android" no menu do
  topo (`components/AndroidTest.tsx` do site; sai quando o jogo estiver na
  Play).
  `snooklegend.app/android` abre em inglês para todo mundo, porque só a
  página inicial escolhe a língua pelo navegador: **em texto em português, o
  endereço é `snooklegend.app/pt/android`**.
- **Mostra que o jogo está vivo**: ranking mundial, perfis dos jogadores,
  torneios, cada um com um cartão de imagem para compartilhar (`…/card.png`).
- **É achado na busca**: guia de regras ilustrado, calculadora de rating,
  título e descrição por página, dados estruturados, `sitemap.xml`.

A página inicial tem as doze ligas (com os emblemas e a cerimônia) e as
capturas do jogo atual, tiradas do próprio jogo por `scripts/make-shots.py`
do site (`tools/screens.py` daqui, com partidas em andamento e o celular);
ainda não tem o trailer. Os links das lojas e das redes
ficam em `src/lib/site.ts` do site (`SOCIAL_PROFILES`, `MS_STORE_URL`,
`ITCH_URL`, os três endereços do teste da Play): uma conta nova entra ali, e
aparece no rodapé e nos dados estruturados.

## Contas nas redes

| Rede | Conta | Língua | Situação em 02/12/2026 |
|---|---|---|---|
| Bluesky | [@snooklegend.app](https://bsky.app/profile/snooklegend.app) | Inglês | 2 seguidores, 2 posts: o lançamento e o trailer (02/12) |
| X | [@snooklegend_app](https://x.com/snooklegend_app) | Inglês | Nenhum seguidor, nenhuma curtida; os mesmos 2 posts do Bluesky |
| Instagram | [@snooklegend.app](https://www.instagram.com/snooklegend.app/) | Português | 2 Reels: um trecho curto de jogo (153 visualizações) e o trailer (260 visualizações nas primeiras 4 horas, em 02/12) |
| Facebook | [facebook.com/snooklegend](https://www.facebook.com/snooklegend) | Português | Os mesmos 2 posts do Instagram, com menos alcance. Divulgado em todos os grupos de sinuca encontrados; a maioria dos posts ainda esperava a aprovação dos administradores |
| Threads | [@snooklegend.app](https://www.threads.com/@snooklegend.app) | Português | Os mesmos posts do Facebook; poucas visualizações, nenhum seguidor |
| TikTok | [@snooklegend](https://www.tiktok.com/@snooklegend) | Português | Conta criada em 02/12/2026; ainda sem posts registrados aqui |
| YouTube | [@snooklegend](https://www.youtube.com/@snooklegend) | Português; o trailer oficial em inglês | Canal criado em 02/12/2026. Trailer oficial, em inglês: [youtube.com/watch?v=Sq6uW8HwoX4](https://www.youtube.com/watch?v=Sq6uW8HwoX4), o endereço para o vídeo da listagem da Play e da página do itch.io (na Microsoft Store o trailer entra como arquivo). Conta sem a verificação dos recursos avançados: os links das descrições não são clicáveis e não há miniatura própria |
| Reddit | (nome da conta a preencher) | | **Banida** depois do primeiro post, denunciada como spam. Não usar e não criar outra |
| Lemmy | (nome da conta a preencher) | | **Banida** depois do primeiro post, denunciada como spam. Não usar e não criar outra |

Sem conta registrada aqui em 02/12/2026: Discord, WhatsApp, Game Jolt,
Mastodon. Cada conta nova entra na tabela no dia em que for criada. **Kwai: o dono decidiu,
em 02/12/2026, não usar.** Não crie conta lá nem proponha de novo.
Antes de tratar qualquer outra conta como existente, confirme com o dono.

Dentro do próprio jogo há mais um canal, o do portal da equipe
([ADMIN.md](ADMIN.md)): o **Mural** do salão (um aviso, um evento ou uma
regra, com botão, fixado por alguns dias), o anúncio para quem está no
salão, a mensagem de boas-vindas, as mensagens para cada jogador, os
presentes, os torneios oficiais e os períodos de moedas e experiência em
dobro. A página `/android` do site foi feita curta para o Mural apontar para
ela.

## E-mails

No domínio `snooklegend.app`:

| Endereço | Uso |
|---|---|
| `support@snooklegend.app` | Suporte aos jogadores: é o que o site e o jogo mostram |
| `contact@snooklegend.app` | Contato geral. O plano de dezembro o usa como remetente para imprensa, criadores de conteúdo e parcerias |
| `admin@snooklegend.app` | Administrativo (é o endereço que [DEPLOY.pt-BR.md](DEPLOY.pt-BR.md) indica para os relatórios de DMARC) |
| `allan@snooklegend.app` | O desenvolvedor |

## Materiais prontos

| Material | Onde | Notas |
|---|---|---|
| Vídeo promocional (trailer) | `tools/video.py` | Grava o próprio jogo, sem ninguém jogando, em 1920×1080, 1080×1080 e 1080×1920, em inglês ou pt-BR ([UX.md](UX.md), "A promotional video"). A partida gravada é contra o Viktor, na regra oficial; outro adversário ou a regra brasileira pedem editar `SCENES` e `settings()` no script |
| Vídeo-aula: efeitos na bola branca | `tools/lesson.py` | Vertical (1080×1920), 79 s, em português, com legendas, música feita para o vídeo e os sons do jogo, sem narração, e capa. Cada efeito é explicado num desenho de lado em câmera lenta e depois mostrado numa tacada roteirizada e gravada pelo próprio jogo; outra aula pede outra lista de tacadas, de legendas e de cortes no script ([UX.md](UX.md), "A captioned lesson"). Feito em 18/12/2026, ainda não publicado |
| Arte das lojas | `store-art/` | Logos, pôster, capa, a arte de destaque da Play, a capa do itch.io, a imagem social de 1200×630 (`tools/store_art.py`) |
| Capturas de tela | `store-art/screenshots/<língua>/`, `store-art/play/screenshots/<língua>/`, `docs/screenshots/`, e as do site em `public/shots/<língua>/` | Em pt-BR, inglês e espanhol; `tools/screens.py` tira novas de qualquer tela. As do site (de 05/12/2026, as mais novas) saem de `scripts/make-shots.py` do site. As da Microsoft Store ainda são da versão 0.8 |
| Textos das lojas | `store-listing/<língua>.md` (Microsoft Store) e `store-listing/play/<língua>.md` (Play) | 27 línguas. Título, descrições, recursos e termos de busca |
| Regras ilustradas | No site: `/pt/regras/`, `/rules/`, `/es/reglas/` | As duas regras, com mesas animadas |
| Cartões para compartilhar | No site: o endereço da página de um jogador ou de um torneio, seguido de `card.png` | Uma imagem pronta para as redes, desenhada na hora |

## Onde ver os números

| Número | Onde |
|---|---|
| Jogadores, contas novas, quem voltou, plataformas, países, horários de pico | Portal da equipe, `admin.snooklegend.app` ([ADMIN.md](ADMIN.md)) |
| Visitas ao site e cliques de download | Vercel Web Analytics (eventos `Download`, `Install command`, `Copy command`, `Microsoft Store`). Os três botões de `/android` ainda não enviam evento |
| Microsoft Store: aquisições e avaliações | Partner Center |
| Android: testadores inscritos, instalações, falhas | Play Console |
| itch.io: visualizações, downloads, impressões | Painel do criador |
| Downloads de cada arquivo de uma versão, estrelas | `gh api repos/allansomensi/snook-legend/releases/latest` e a página do repositório |
| Redes: alcance, seguidores | O painel de cada rede |

Uma vez por semana os números vão para a tabela do
[diário](MARKETING-LOG.md), com a data.

## O que já se aprendeu

1. **Estrear numa comunidade com o link do jogo dá banimento.** Aconteceu no
   Reddit e no Lemmy, no primeiro post, por denúncia de spam.
2. **Grupos de sinuca no Facebook seguram post de divulgação.** A maioria
   ficou esperando a aprovação dos administradores.
3. **O feed de vídeo curto entrega mesmo sem seguidores.** Os dois Reels
   tiveram 153 e 260 visualizações com a conta quase zerada. Nenhuma outra
   conta do jogo fez isso.
4. **A Microsoft Store traz gente sozinha.** É a maior origem conhecida de
   jogadores (6 de 20), sem divulgação apontando para ela.
5. **O mesmo anúncio em contas sem seguidores não alcança ninguém.** Foi o
   caso do Bluesky, do X e do Threads.

## Para assistentes de IA

- Leia a tabela das contas e o diário antes de propor um canal. Não proponha
  de novo o que já consta como feito, nem o uso das contas banidas.
- As regras da divulgação (sem rosto, sem redes pessoais, do zero, pouco
  dinheiro) valem para toda sugestão.
- Depois de qualquer ação de divulgação (um post, uma listagem nova, um
  e-mail a um criador, uma mudança no texto de uma loja), acrescente a
  entrada no diário e atualize a tabela desta página que mudou.
- Todo número leva a data e a origem. Sem número novo, mantenha o antigo com
  a data dele.
- Não invente conta, endereço nem resultado. O que não foi confirmado pelo
  dono fica marcado "a preencher" ou "a confirmar".
- Texto para o Flathub não é com você: lá, tudo é escrito à mão.
- Os textos das lojas ficam em `store-listing/`: a Microsoft Store recebe os
  dela pelo workflow, a Play é copiada à mão ([ANDROID.md](ANDROID.md), "A
  página na Play").
