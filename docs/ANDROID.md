# Android (Google Play)

O jogo vai para o Android como um app de verdade, feito **do mesmo código**
das outras versões: a física, as regras, a IA, o online, as telas e as
traduções são os mesmos do desktop (`crates/client`). O que é só do Android
é pouco e fica isolado:

| Arquivo | O que é |
|---|---|
| `crates/android/` | a biblioteca que o app carrega (`libsnooklegend.so`): só dá ao Java os nomes que ele chama e inicia o jogo (`snook_legend_client::run`) |
| `crates/client/src/android.rs` | o que o jogo pede à activity (abrir um link, a página na Play, ir para o fundo, notificar) e o que ela conta ao jogo (o teclado, o app em primeiro plano) |
| `crates/client/src/touch.rs` | a tela de toque: o teclado na tela, os gestos de dois dedos, o que muda na interface |
| `android/java/app/snooklegend/` | a activity (Java): a superfície do jogo, o teclado (com acentos, emoji e composição de CJK), a área segura do notch, Voltar, tela sempre acesa, notificações |
| `android/AndroidManifest.xml`, `android/res/` | o manifesto, o tema, o nome e o ícone adaptativo |
| `vendor/miniquad/` | o backend Android do miniquad, com as correções do jogo (veja `vendor/README.md`) |
| `tools/android.py` | monta o app: o `.aab` para a Play e o `.apk` para instalar à mão |
| `.github/workflows/android.yml` | confere o build a cada push; numa tag de versão, gera tudo assinado e envia à Play |
| `store-art/play/` | o ícone da Play (512×512); a arte de destaque e as capturas (veja [A página na Play](#a-página-na-play)) |

## O que muda no celular

- **A mesa feita para os polegares** (`hud::columns_layout`, no celular
  deitado). O placar fica sozinho no alto, centralizado, com de quem é a
  vez embaixo; os controles ficam numa coluna de cada lado da mesa, que é
  enquadrada entre elas, maior:
  - **Esquerda (o polegar que prepara)**: Menu; a barra de força em pé
    (segue o dedo: o comprimento da barra vai de vazia a cheia) e, no pé,
    onde o polegar descansa, a **mira fina**: uma roda que se arrasta
    para os lados, com as setas ◀ ▶ em cima.
  - **Direita (o polegar que decide)**: no alto o dock do chat (chat,
    reações e frases prontas; offline, o Histórico) e a câmera e o
    replay; depois o efeito e a elevação (os painéis abrem ao lado, sobre
    a mesa); no pé, sozinha, a **tacada**.
  - **Sem tacada sem querer**: a mira fina e a tacada ficam em lados
    opostos, nada mais fica perto da tacada, e ela só dispara com um toque
    que começa e termina nela (`Ui::began_on`), sem a margem de dedo dos
    outros botões.
  - Tudo em milímetros (`hud::bar_zoom`, cerca de 0,2 mm por unidade):
    botões de 6 a 12 mm. O espectador e as partidas gravadas mantêm a
    barra de baixo.
- **Toque.** O primeiro dedo é o mouse: toda tela funciona como no
  desktop. **Dois dedos** giram a mesa (como o botão direito) e **pinça**
  dá zoom (a barra fina de zoom do desktop não aparece); no showroom da
  loja, um dedo gira e a pinça dá zoom. Uma pinça sobre um botão não o
  aperta, e um **toque longo** mostra a dica do que está sob o dedo (um
  toque normal não mostra nenhuma).
- **Jogabilidade sem desvantagem para o mouse.** O dedo é menos exato
  que o mouse e esconde o que está embaixo dele; o jogo compensa, para
  que celular e computador joguem de igual para igual:
  - **Dois dedos nunca mexem na mira**: girar a mesa ou dar zoom desfaz o
    que o primeiro dedo começou (a mira e a bola na mão voltam para onde
    estavam), e soltar não vale como toque. Cada gesto é uma coisa só:
    a pinça só dá zoom, arrastar com dois dedos só gira (uma pinça na
    vista de cima não a troca pela 3D).
  - **Toque vs. arraste** com a folga de um dedo (10 unidades, não 4
    pixels), e **um toque numa bola mira na bola mais perto do dedo**; o
    taco se pega com a margem de um dedo.
  - **O dedo que sai da tela** rola um pouco: se ele estava parado, a
    mira de logo antes é a que fica.
  - **Efeito, elevação e força**: arrastar move o ponto da tacada, o taco
    ou a força pelo movimento do dedo, de onde estavam e mais devagar (o
    dedo não esconde nada e acerta tão fino quanto o mouse e a sua roda);
    um toque sem arrastar põe onde se tocou, como um clique.
  - **As setas da mira fina** giram um passo por toque e, seguradas,
    giram continuamente: devagar no começo (como Shift no teclado),
    depois cada vez mais rápido (como segurar A/D).
  - **Bola na mão**: a branca acompanha o movimento do dedo, de onde
    estava, em vez de pular para baixo dele: arraste de qualquer ponto da
    mesa e veja a bola o tempo todo.
- **Tamanhos em milímetros.** A activity passa ao jogo a densidade da
  tela (a mesma pela qual o Android dimensiona os próprios apps, que segue
  o "tamanho da exibição" que o jogador escolhe), e o jogo a usa em duas
  coisas, sem mudar nada do desktop:
  - **Alvos de toque do tamanho de um dedo** (`Ui::hit` em
    `crates/client/src/ui.rs`): todo botão, aba, seletor, campo e controle
    deslizante aceita o toque numa área de cerca de 7 mm ao redor dele
    (o Android pede 48 dp), sem mudar o desenho; quando duas áreas se
    sobrepõem, vence o alvo mais perto do dedo, e nada fora de uma lista
    rolada é tocado.
  - **Todas as telas maiores no celular** (`Ui::page`): o menu, o salão,
    contra o computador, dois jogadores, a rede local, a loja e a
    coleção, o perfil, o ranking, a caixa de entrada, as configurações e
    os diálogos sobre qualquer tela são diagramados numa tela menor e
    desenhados maiores, até o texto ficar com cerca de 2,1 mm (como nos
    apps do próprio celular), sem que a página fique com menos altura do
    que precisa (`ui::PAGE_HEIGHT`, 440 unidades). O texto é gerado no
    tamanho real da tela, então fica nítido. Num tablet ou num celular
    grande a página fica como está.
  - **Páginas baixas se ajustam** (`ui::short_page`, só no celular):
    formulários viram duas colunas (dois jogadores, rede local), listas
    rolam com linhas do tamanho de um dedo (os rivais, o circuito, a
    coleção), o perfil deixa o cabeçalho só com o nome (os cartões de
    rating ficam na coluna do resumo) e as Conquistas alternam medalhas e
    reações; diálogos mais altos que a tela (o cartão de uma medalha)
    encolhem só o necessário para caber.

  **Para quem mantém o jogo:** uma tela nova e densa é desenhada dentro de
  `ui.page(ui::PAGE_HEIGHT, |ui| …)` (veja `lib.rs`) e só precisa de
  listas que rolem; para ver como ela fica num celular:

  ```bash
  SNOOK_LEGEND_TOUCH=1 SNOOK_LEGEND_DPI=420 python3 tools/screens.py --out /tmp/phone --langs pt-BR --sizes 2400x1080,1280x720 --only <tela>
  ```
- **A interface fica do maior tamanho que as telas permitem** (560
  unidades de altura em vez de 720), e nada fica destacado onde foi o
  último toque. Os textos dizem "toque" em vez de "clique", "dispositivo"
  em vez de "computador", sem as teclas (`TOUCH_TEXTS` em
  `crates/client/src/i18n.rs`, traduzidos nas 27 línguas).
- **Teclado na tela** ao tocar num campo de texto. Ele digita acentos,
  emoji, japonês, chinês e coreano, e corrige o que compõe. Ele cobre a
  parte de baixo da tela, e a interface desliza para cima só o necessário
  para o campo em que se digita ficar à vista logo acima dele (o login, o
  chat), voltando ao lugar quando ele some.
  Guardado pelo jogador (Voltar), o campo solta o foco; um toque nele traz
  o teclado de volta. O campo pega o dedo quando ele **levanta** (um
  toque), não quando encosta: um arrasto que começa num campo rola a
  janela ou a lista em que ele está, sem abrir o teclado
  (`Ui::field_press`).
- **Voltar** faz o que o Esc faz: fecha diálogos e volta telas. No menu
  principal, com nada aberto, leva o jogo para o fundo, como os outros apps
  fazem. Por isso **não há o botão Sair** no celular.
- **Só o que o celular tem**: sem a aba Controles (teclas), sem "Tela
  cheia" (é sempre) e sem a sensibilidade da mira do mouse nas
  configurações; a ajuda de controles da partida (Menu → controles)
  descreve os toques.
- **Tela cheia de verdade**: as barras do sistema somem (um deslize as
  mostra por um instante), e o jogo fica fora do recorte da câmera. A tela
  não apaga durante a partida nem procurando adversário; nos menus ela
  apaga no tempo do próprio celular, como nos outros apps
  (`keepScreenOn`/`letScreenSleep` em `MainActivity.java`).
- **Notificações**: com o jogo no fundo, convites, "Jogar agora" que achou
  alguém e a vez numa partida diária viram notificações do Android (um
  toque abre o jogo). A permissão (Android 13+) é pedida uma vez, quando o
  jogador entra com uma conta.
- **Lembretes com o jogo fechado**: a sequência diária prestes a acabar
  (três horas antes) e a copa da semana prestes a começar (uma hora antes),
  no máximo um por dia e nunca de noite (entre 9h e 22h). Enquanto roda, o
  jogo calcula os próximos (`crates/client/src/reminders.rs`) e os entrega
  aos alarmes do próprio Android (`ReminderReceiver.java`), sem servidor
  nem serviço de push e sem permissão nova. A chave fica em Configurações →
  Som → Notificações. Se o celular reinicia, os que esperavam se perdem
  até o jogo abrir de novo.
- **Avaliação na Play**: depois de uma vitória, a partir da terceira, o jogo
  pede o cartão de avaliação do próprio Google
  ([In-App Review](https://developer.android.com/guide/playcore/in-app-review)),
  no máximo a cada 60 dias (`share::Review`). **O Google decide se ele
  aparece** e não conta ao jogo se apareceu; num `.apk` instalado à mão
  nunca aparece. Para testar, use o teste interno da Play. As regras do
  Google: nenhuma pergunta antes do cartão e nenhum botão que o chame (o
  botão "Avaliar" das configurações abre a página da loja).
- **No fundo, sai do servidor**: fora da tela (Início, outro app, a tela
  apagada) o jogador aparece logo como "ausente" no salão; depois de 2
  minutos (`ASLEEP_AFTER` em `crates/client/src/lib.rs`) o jogo fecha a
  conexão e sai do salão, como se tivesse sido fechado, em vez de parecer
  online enquanto o celular o mantém na lista de apps recentes. A sessão
  fica: de volta à tela, o jogo reconecta sozinho. Durante uma partida
  online ele não sai. Depois desses 2 minutos, não chegam mais
  notificações até o jogo voltar à tela. Fora da tela o jogo roda 4 vezes
  por segundo sem desenhar nada (o contexto gráfico fica numa superfície
  de 1×1, ver `vendor/README.md`); até a 0.14.7 o laço do miniquad girava
  sem parar nesse tempo (um núcleo inteiro ocupado, o celular esquentando)
  e o jogo em si ficava parado, então nem as notificações nem a saída do
  servidor chegavam a acontecer.
- **Atualizações pela Play**: o jogo nunca se substitui sozinho. Quando o
  servidor recusa uma versão antiga, o botão abre a página do jogo na Play.
- **Sem compras com dinheiro real nesta versão.** A política da Play pede
  que jogos vendam itens digitais pelo Google Play Billing, que esta versão
  ainda não tem. Como a versão da Microsoft Store sem os add-ons, a aba
  Moedas explica que as moedas vêm de jogar, a aba VIP só aparece para quem
  já é VIP, e o pacote de boas-vindas e o VIP de presente não aparecem.
  Moedas, itens e VIP comprados em outra versão continuam valendo na mesma
  conta (`channel::app_store` em `crates/client/src/channel.rs`).
- **Gráficos e bateria** (o jogo não pode esquentar o celular):
  - A qualidade padrão no celular é **Média** (antisserrilhado 2×). Na
    primeira vez o jogo mede o menu: abaixo de 40 quadros por segundo vai
    para Baixa, abaixo de 55 sai de Alta/Ultra para Média
    (`pace::graphics_for`). Quem já tinha Alta da medição antiga passa uma
    vez para Média (`Config::tune_for_phone`), com o aviso de sempre;
    Ultra, que só se escolhe à mão, fica.
  - **A cena 3D em menos pixels** (`post::phone_scene_scale`): o lado
    menor da tela no máximo 600 pixels na Baixa, 768 na Média e 1080 na
    Alta, nunca menos da metade; a interface por cima continua na
    resolução da tela, com o texto nítido. Ultra desenha todos os pixels.
    Se a placa não desenha numa imagem própria, a cena vai direto para a
    tela, como antes.
  - **Quadros só quando precisa** (`crates/client/src/pace.rs`): com algo
    se mexendo (dedo na tela, bolas rolando, o computador ou o adversário
    na mesa, a interface animando) são 60 por segundo (na Baixa, 60 ou 30,
    à escolha do jogador; sem limite na Ultra); parado, 30 (20 na Baixa, 60 na Ultra) e, depois de
    12 segundos sem toque, 15 (30 na Ultra; 24 na Alta com o cenário
    animado, que se mexe sozinho). Uma câmera girando ganha
    quadros para não andar aos saltos. Um toque traz o ritmo cheio na hora.
    No desktop é o vsync de sempre; `SNOOK_LEGEND_PACE=1` imita o celular e
    `SNOOK_LEGEND_SCENE_SCALE=0.6` a cena reduzida, para testar.
  - **Baixa a 60** (`pace::Governor`, o padrão): se o celular não chega a
    60, a mesa vai sendo desenhada em menos pixels (até 60% da resolução
    da Baixa); se nem assim, fica em 30 firmes em vez de oscilar. Em
    Configurações → Gráficos → Quadros por segundo dá para escolher 30 e
    poupar bateria.
  - Antisserrilhado no máximo 4×. A tela de 90 ou 120 Hz é pedida a 60
    quadros.
- **Áudio** pausa com o app no fundo; o online continua conectado enquanto
  o Android deixar (a reconexão de sempre cuida do resto).

**Identidade na Play:** `app.snooklegend` (`APPLICATION_ID` em
`tools/android.py`). Depois do primeiro envio à Play ela **nunca mais muda**;
até lá, é só trocar a constante. Android 8.0 (API 26) ou mais novo; o app
mira a API 36, o que a Play exige de apps novos desde 31/08/2026. Três
processadores: `arm64-v8a` (quase todos os celulares), `armeabi-v7a`
(celulares antigos e Android Go) e `x86_64` (Chromebooks e emuladores); a
Play entrega a cada aparelho só o seu. As bibliotecas de 64 bits saem
alinhadas para páginas de 16 KB, que a Play exige das atualizações a partir
de 2027.

## Montar o app

Precisa de:

- Rust com os alvos do Android:

  ```bash
  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
  ```

- o Android SDK (`ANDROID_HOME`) com `platforms;android-36` e
  `build-tools;36.0.0`, e o NDK r27 ou mais novo (`ANDROID_NDK_HOME`, ou o
  mais novo em `$ANDROID_HOME/ndk`):

  ```bash
  sdkmanager "platforms;android-36" "build-tools;36.0.0" "ndk;28.2.13676358"
  ```

- um JDK 17 ou mais novo. O `bundletool` e as bibliotecas do Google para a
  avaliação na Play (`LIBRARIES` em `tools/android.py`) são baixados
  sozinhos na primeira vez (e conferidos pelo SHA-256).

Então:

```bash
python3 tools/android.py
```

gera em `target/android/` o `snook-legend-<versão>.aab` (para a Play) e o
`snook-legend-<versão>.apk` (os três processadores, para instalar à mão).
Para testar mais rápido, só o processador do seu celular:

```bash
python3 tools/android.py --abi arm64-v8a --apk
```

Sem a chave de upload, ele assina com uma chave de depuração (criada uma
vez em `target/android/debug.keystore`) e põe `-debug-key` no nome: serve
para instalar à mão, a Play recusa. Para conferir o código que só o Android
compila:

```bash
python3 tools/android.py --clippy --abi arm64-v8a
```

Para instalar num celular com a depuração USB ligada:

```bash
adb install -r target/android/snook-legend-0.13.1-debug-key.apk
```

e para ver o que o jogo escreve (e um erro, se fechar sozinho):

```bash
adb logcat -s SnookLegend SAPP
```

**Ver a interface do celular sem um celular:** um build de desenvolvimento
liga o modo toque com `SNOOK_LEGEND_TOUCH=1`; com `--window 2400x1080` ele
fica do tamanho de um celular comum:

```bash
SNOOK_LEGEND_TOUCH=1 cargo run -p snook-legend -- --window 2400x1080
```

O `tools/screens.py` fotografa todas as telas assim (exporte
`SNOOK_LEGEND_TOUCH=1` e use `--sizes 2400x1080,1280x720`). Com
`SNOOK_LEGEND_KEYBOARD_HEIGHT=540`, um campo com foco faz de conta que um
teclado de 540 pixels cobre a tela, para ver a interface deslizar.

**O ícone** é desenhado pelo jogo (`crates/client/src/icon.rs`), em
camadas: o pano até as bordas e a bola dentro da zona segura, para que o
formato de cada launcher (círculo, squircle, quadrado arredondado) nunca
corte o emblema; mais a silhueta para os ícones temáticos do Android 13 e
o ícone das notificações. Para refazer os arquivos de `android/res/` e o
ícone da Play:

```bash
cargo test --release -p snook-legend export_android_icons -- --ignored
```

## Uma vez só: preparar a Play

### 1. A conta e o app

1. Crie a conta de desenvolvedor no [Play Console](https://play.google.com/console)
   (taxa única de US$ 25). Uma conta **pessoal** criada depois de
   13/11/2023 precisa de um **teste fechado com pelo menos 12 testadores
   por 14 dias seguidos** antes de publicar em produção (veja o passo 5).
   Uma conta de **organização** (com CNPJ e número D-U-N-S) não precisa.
2. **Criar app**: nome "Snook Legend", idioma padrão Português (Brasil),
   **Jogo**, **Gratuito**. Marque as declarações.

### 2. A chave de upload e o Play App Signing

A Play assina o app que chega aos jogadores com a chave dela (Play App
Signing). Você assina o que envia com a sua **chave de upload**. Crie-a uma
vez e **guarde o arquivo e as senhas num lugar seguro** (sem ela não dá para
enviar versões novas; perdida, a Play pode trocá-la, mas demora):

```bash
keytool -genkeypair -v -keystore snook-legend-upload.jks -alias upload -keyalg RSA -keysize 4096 -validity 10000
```

No GitHub (**Settings → Secrets and variables → Actions → Secrets**), crie:

| Secret | Valor |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | o arquivo em base64: `base64 -w0 snook-legend-upload.jks` |
| `ANDROID_KEYSTORE_PASSWORD` | a senha do keystore |
| `ANDROID_KEY_ALIAS` | `upload` |
| `ANDROID_KEY_PASSWORD` | a senha da chave (se for a mesma, repita) |

Para montar assinado no seu computador, as mesmas quatro como variáveis de
ambiente `SNOOK_LEGEND_ANDROID_KEYSTORE` (o caminho do arquivo) ou
`SNOOK_LEGEND_ANDROID_KEYSTORE_BASE64`, `SNOOK_LEGEND_ANDROID_KEYSTORE_PASSWORD`,
`SNOOK_LEGEND_ANDROID_KEY_ALIAS` e `SNOOK_LEGEND_ANDROID_KEY_PASSWORD`.

### 3. O primeiro envio é à mão

A API da Play só aceita versões depois que o app recebeu um `.aab` pelo
Console. Rode o workflow **Android** à mão (Actions → Android → Run
workflow, na tag da versão, com **release** marcado), baixe o artefato e,
no Play Console, **Testar e lançar → Teste interno → Criar versão**:
envie o `.aab`. Aceite o Play App Signing quando ele perguntar.

### 4. O conteúdo do app (Play Console → Política → Conteúdo do app)

- **Política de privacidade**: `https://snooklegend.app/pt/privacidade/`.
- **Anúncios**: não tem.
- **Acesso ao app**: tudo funciona sem conta (contra o computador, dois
  jogadores, rede local); o online pede uma conta, que qualquer um cria no
  próprio jogo. Se a revisão pedir, dê uma conta de teste.
- **Classificação de conteúdo** (questionário IARC): jogo de sinuca, sem
  violência, sem apostas com dinheiro (as moedas não valem dinheiro e não
  saem do jogo); **interação entre usuários: sim** (chat, mensagens
  privadas, com denúncia e bloqueio); compras no app: **não** nesta versão.
- **Público-alvo**: 13 anos ou mais é o mais simples (com menores de 13, a
  Play aplica a política de Famílias). O chat já segue a Lei 15.211/2025
  (desligado até o jogador dizer a idade).
- **Segurança dos dados**: preencha conforme a política de privacidade. Em
  resumo, o que o servidor do jogo guarda: o nome de usuário e o e-mail de
  recuperação (opcional) da conta, as partidas, a classificação, as
  mensagens do chat e privadas, as denúncias, o endereço IP (segurança e
  limites de uso) e o aparelho em que o jogo roda (sistema, loja de onde
  veio, versão e processador, para as estatísticas da equipe; nenhum
  identificador do aparelho); tudo **criptografado em trânsito** (wss/https), nada
  vendido nem compartilhado para publicidade, e o jogador pode pedir a
  exclusão da conta pelo contato da política. O app não coleta localização,
  contatos, fotos nem identificadores de publicidade.
- **App de notícias, saúde, governamental, financeiro**: não.

### 5. O teste fechado (conta pessoal)

**Testar e lançar → Teste fechado → Criar faixa**, adicione os testadores
(uma lista de e-mails ou um Grupo do Google) e publique uma versão nela. Os
12 testadores precisam **aceitar o convite e manter o app instalado por 14
dias seguidos**. Sua comunidade (Discord, grupos, amigos) é o melhor lugar
para achá-los, e o teste já serve de divulgação. Depois, **Painel →
Solicitar acesso à produção**.

Feito: teste fechado de 01/12/2026, acesso à produção pedido depois dos 14
dias, e o jogo em produção desde 21/12/2026. Daqui em diante, cada versão vai
para a faixa **Produção** (ou passa pelo teste fechado e é promovida).

### 6. Envios automáticos (opcional, depois do primeiro)

Para que cada versão publicada (`publish.yml`) vá sozinha para a Play:

1. No Google Cloud, crie uma **conta de serviço** e uma chave JSON para ela;
   no Play Console, **Usuários e permissões → Convidar usuário**: o e-mail
   da conta de serviço, com permissão para lançar versões do app.
2. No GitHub, o secret `GOOGLE_PLAY_SERVICE_ACCOUNT_JSON` com o conteúdo do
   JSON, e a variável `GOOGLE_PLAY_TRACK` com a faixa: `internal`, `alpha`
   (teste fechado), `beta` (teste aberto) ou `production`. Com o jogo em
   produção (desde 21/12/2026), `production` é a que chega aos jogadores.

A partir daí, cada tag `v*` gera o `.aab` assinado e o envia a essa faixa.
Sem a variável, o workflow só gera os arquivos (artefatos da execução), e
você os envia pelo Console.

## Lançar uma versão

Nada muda no processo de sempre ([RELEASING.md](RELEASING.md)): quando o
`publish.yml` cria a tag, ele também inicia o workflow **Android** nela.
Enquanto a chave de upload não estiver nos secrets (passo 2), a tag ainda
gera os arquivos, assinados com uma chave de depuração (para instalar à
mão; a Play os recusa), com um aviso na execução. O
número da versão na Play (`versionCode`) vem da versão do `Cargo.toml`:
`0.13.1` é `130199`, `0.14.0-beta.2` é `140002` (uma pré-versão vem antes
da sua versão). Ele sempre cresce, como a Play exige.

As **novidades** de cada versão na Play você escreve no Console ao lançar
(pode copiar de `crates/client/whatsnew/`).

**Símbolos de depuração**: o `.aab` já leva os símbolos do código nativo
(a tabela de símbolos de `libsnooklegend.so` de cada processador, em
`BUNDLE-METADATA/com.android.tools.build.debugsymbols/`), e a Play os lê
sozinha: as falhas e os ANRs no Play Console mostram as funções do jogo em
vez de endereços. A biblioteca que vai dentro do app continua sem símbolos
(do mesmo tamanho de antes); as duas cópias têm o mesmo build ID, que é
como a Play as casa. Não há o que enviar à parte. O aviso **"Não há um
arquivo de desofuscação"** pode ser ignorado sempre: ele é para código
Java ofuscado com R8/ProGuard, e a activity do jogo não é ofuscada.

## A página na Play

- **Ícone**: `store-art/play/icon-512.png` (512×512, a Play arredonda os
  cantos).
- **Arte de destaque** (1024×500): `store-art/play/feature-graphic.png`.
- **Capturas de tela**: `store-art/play/screenshots/<língua>/` (1920×1080,
  em português, inglês e espanhol; para outra língua, use as em inglês).
  Tiradas do jogo no modo toque, na densidade de um celular (o layout do
  celular: os controles nas laterais da mesa), contra o servidor de
  exemplo do `tools/screens.py`; a Play pede 16:9, por isso 1920×1080:

  ```bash
  SNOOK_LEGEND_TOUCH=1 SNOOK_LEGEND_DPI=420 python3 tools/screens.py --out /tmp/play --langs pt-BR,en,es --sizes 1920x1080 --only match-3d,match-8ball,setup-free,lounge-players,profile-rating,ranking
  ```
- **Textos**: `store-listing/play/<língua>.md` (título até 30 caracteres,
  descrição curta até 80, descrição completa até 4000). A descrição curta
  não pode falar de preço ("free", "grátis" e as palavras de cada
  língua): com elas o Console avisa que a Play não promove o app.
- **Categoria**: Jogos → Esportes. **Tags**: sinuca, bilhar, multijogador.

## Próximos passos

- **Compras pela Play (Google Play Billing)**: moedas e VIP vendidos pela
  Play, como na Microsoft Store (`msstore.rs` é o modelo): a biblioteca de
  Billing na activity, os produtos no Play Console e o servidor conferindo
  cada compra com a API da Play antes de creditar.
- **iOS**: o miniquad também roda no iPhone; o mesmo caminho (uma
  biblioteca, um projeto Xcode pequeno) com um Mac e a conta da Apple.
