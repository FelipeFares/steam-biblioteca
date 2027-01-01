# Minha Estante

Todos os seus jogos, de todas as lojas: um app para Windows, para explorar a sua biblioteca da Steam, com os jogos da Família Steam, e a da Epic e da GOG. Ele cruza a **duração** de cada jogo (HowLongToBeat) com a **nota no Metacritic** e agrupa tudo por **estilo e mecânica**.

O que o app mostra:

- um gráfico de nota × horas para zerar, com os quadrantes "curtos e aclamados", "épicos aclamados" e assim por diante;
- os seus jogos divididos em 21 estilos (soulslike/metroidvania, roguelike, JRPG, estratégia...), com a nota média e a campanha típica de cada um;
- **Já tenho?**: antes de comprar, você cola uma lista copiada da loja da Steam, e ele diz quais jogos já estão na sua biblioteca, na da família ou nas suas outras lojas;
- **Novos na estante**: os jogos que acabaram de chegar, com a duração e botões para dizer em um clique o que fazer com cada um;
- **O que jogo hoje?**: você diz quanto tempo tem, e ele sugere três jogos, com o motivo de cada um: dois do seu gosto e um para variar. Dá para pedir só os que rodam bem no Steam Deck;
- **Quase lá**: os jogos que você começou e não terminou, com quanto falta e há quanto tempo estão parados;
- uma revisão rápida dos jogos que você já abriu, para dizer com um clique se zerou, largou ou ainda joga;
- **Completar durações**: passa pelos jogos sem tempo de campanha, um por vez, já com os resultados do HowLongToBeat para escolher com um clique;
- uma lista completa com filtros por estilo, mecânica, duração, nota, situação e como o jogo roda no Steam Deck (nota do ProtonDB), que dá para exportar para uma planilha do Excel;
- **Todas as lojas na mesma lista**: os jogos da Epic e da GOG aparecem junto com os da Steam, com filtro por loja. O que você tem em mais de uma aparece uma vez só, como o da Steam, com o aviso "Também na Epic e na GOG";
- **Suas estatísticas**: zerados e abandonados ano a ano, horas, suas notas comparadas com as do Metacritic e os estilos que você mais larga.

## Baixar o app (Windows)

Em [Releases](https://github.com/FelipeFares/steam-biblioteca/releases), baixe o instalador `.exe` (ou o `.msi`) da versão mais recente. O app é feito em Rust com [Tauri](https://tauri.app): não precisa de conta nem de chave de API.

- Na primeira vez, ele lê a biblioteca do cliente Steam deste PC e busca a duração de cada jogo no HowLongToBeat, um por vez. Numa biblioteca de ~3.000 jogos, isso leva cerca de uma hora, mas a biblioteca já aparece no começo e as durações vão chegando aos poucos. Depois, ele se atualiza sozinho ao abrir e, com o app aberto, sempre que a Steam grava algo novo neste PC; só busca a duração dos jogos novos. Na primeira vez que a versão 0.6.3 abre, ela também tenta de novo, uma única vez, os jogos que as versões anteriores não acharam.
- **Já tenho?** confere uma lista de jogos: selecione-os na loja da Steam (carrinho, lista de desejos ou busca), copie e aperte Ctrl+V no app, fora de um campo de texto. Links e nomes, um por linha, também valem. Para cada um, a resposta é "já está na biblioteca", "não encontrei" ou "não sei", que aparece em pacotes, DLCs e nomes só parecidos.
- **Comprou um jogo e ele não apareceu?** A Steam pode demorar a gravar a compra no disco, e é de lá que o app lê. Feche a Steam por completo (menu Steam → Sair) e abra-a de novo. O alto da janela mostra de quando são os dados da Steam.
- **Os jogos da Epic e da GOG** aparecem quando o Epic Games Launcher ou o GOG Galaxy está instalado neste PC, com você conectado. Eles aceitam status, nota, data e duração, e os zerados contam nas estatísticas, mas não têm estilo nem Metacritic: não entram no mapa, nos estilos e nas sugestões. Do GOG Galaxy, o app usa só os jogos da própria GOG. Se você desinstalar um deles, o app mantém a última lista que leu.
- **Jogar na Steam** abre o jogo direto no cliente Steam.
- Cada jogo pode ter um **status** (quero jogar, jogando, já joguei, zerei, abandonei, não me interessa), o lugar onde você jogou e uma nota de 0 a 10.
- **Corrigir duração** troca um tempo errado ou ausente: você escolhe o jogo certo no HowLongToBeat ou digita as horas. Atualizar a biblioteca não desfaz a correção.
- **Configurações** reúne as escolhas do app: a conta e a pasta da Steam, a velocidade da busca de durações e a cópia de segurança. A cópia guarda os status, notas e correções numa pasta que você escolhe, como a do OneDrive; dali também dá para exportar e importar.
- Quando sai uma versão nova, aparece o botão **Instalar a versão…**. (A 0.1.0 não tem isso: para sair dela, baixe o instalador.)
- Os dados ficam em `%APPDATA%\io.github.felipefares.estantesteam`.
- O instalador não é assinado: o Windows pode avisar que o editor é desconhecido. Clique em "Mais informações" e depois em "Executar assim mesmo".

### Compilar o app

Requer [Rust](https://rustup.rs), Node.js e, no Windows, as Visual Studio Build Tools com C++.

```powershell
cd app
npm install
npm run dev      # abre o app em modo de desenvolvimento
npm run build    # gera os instaladores em app/src-tauri/target/release/bundle
```

Testes: `npm test` em `app` (sugestões, listas coladas e jogos novos) e `cargo test` em `app/src-tauri` (o resto). Para ler a Steam deste PC e fazer uma busca real no HowLongToBeat, use `cargo test -- --ignored`.

### Publicar uma versão

Mude a versão em `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml` e `app/package.json`, escreva em `NOVIDADES.md` o que ela traz (Melhorias e Correções) e leve a mudança ao `main`. Esse texto vai para a release; sem ele, os testes falham e nada é publicado. Depois, em [Actions → Release](https://github.com/FelipeFares/steam-biblioteca/actions/workflows/release.yml), clique em **Run workflow**, com a branch `main`. Enviar uma tag também funciona (`git tag v0.2.0 && git push origin v0.2.0`), mas use só um dos dois. O GitHub Actions compila, assina, confere os arquivos e só então publica a release, com o `latest.json` que o app consulta para saber se há versão nova. A tag precisa ser igual à versão do app.

A assinatura usa a chave do segredo `TAURI_SIGNING_PRIVATE_KEY`. Guarde uma cópia: os apps instalados só aceitam versões assinadas com ela. Num fork, gere a sua com `npx tauri signer generate` e troque a `pubkey` e o endereço em `tauri.conf.json`.

## Como funciona

Tudo é lido do **cache local do cliente Steam** neste computador:

- `appcache/appinfo/appinfo_00..ff.vdf` (formato v42, dos clientes desde dezembro de 2026) ou o antigo `appcache/appinfo.vdf`: nome, tipo, tags e nota no Metacritic;
- `appcache/packageinfo.vdf` e `appcache/librarycache`: quais jogos estão na sua biblioteca, próprios e da Família, e as capas;
- `userdata/<conta>/config/localconfig.vdf`: as suas horas jogadas.

O app só lê esses arquivos: não muda nada na Steam e não pede login. Das outras lojas, ele lê, em `%ProgramData%`, o banco do GOG Galaxy (`galaxy-2.0.db`) e o catálogo do Epic Games Launcher antigo (`catcache.bin`); do launcher novo, os arquivos de `%LocalAppData%\com.epicgames.eglv2\cache`. Com ele aberto, olha as datas deles a cada 15 segundos para saber se há algo novo.

A pasta da Steam e a conta (a última que entrou) são detectadas automaticamente. Para trocar, use **Configurações**, que lista as contas pelo nome e abre sozinha quando o app não consegue descobrir. As variáveis `STEAM_PATH` e `STEAM_ACCOUNT`, das versões anteriores, ainda valem quando não há uma escolha ali.

## Avisos

- **Dados pessoais:** a biblioteca, os status e as notas ficam só no seu computador, e na pasta de cópia, se você escolher uma. Pela internet, o app envia o nome dos jogos ao HowLongToBeat para buscar a duração e o número de cada jogo na Steam ao ProtonDB para buscar a nota do Steam Deck, e baixa a lista de tags da Steam, as fontes do Google Fonts e, do GitHub, as versões novas. A lista colada em **Já tenho?** não sai do computador; o nome de um jogo dela só vai ao HowLongToBeat se você clicar em "Ver duração".
- **HowLongToBeat:** não tem API oficial. O app consulta um jogo por vez, com pausas, e espera quando o site recusa. A cada recusa fica mais lento e, se elas continuarem, para e guarda o que já achou. Respeite o site: não aumente o ritmo.
- O pareamento com o HowLongToBeat é feito pelo nome (mais o ano de lançamento). Quando o nome inteiro não dá resultado, o app tenta sem o que a Steam costuma acrescentar (ano, edição, remaster, expansão). Por isso, alguns jogos podem ser associados à versão errada. Use **Corrigir duração** nesses casos.
- Jogos que são só multiplayer geralmente não têm tempo de campanha.
- O formato binário do cache da Steam não é documentado e pode mudar com atualizações do cliente.
