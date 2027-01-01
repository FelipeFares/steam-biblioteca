# Novidades

O que mudou em cada versão. A parte de cada uma vai para o texto da release no GitHub: sem ela, a versão não é publicada.

## 1.2.0

### Melhorias

- **O que jogo hoje?** tem a opção "Só os que rodam bem no Steam Deck", que usa as notas do ProtonDB.
- O app reconhece mais edições, na Epic e na GOG, de um jogo que você tem na Steam, como "Legacy Edition", "The Final Cut" e "The Complete Edition": ele aparece uma vez só na lista, com o aviso "Também na Epic" ou "na GOG".
- Enquanto busca as durações, o app diz quando são as dos jogos da Epic e da GOG, que isso é só na primeira vez e que ele continua de onde parou se você fechar.

## 1.1.1

### Melhorias

- A nota do ProtonDB, na lista, virou um selo com a cor de cada nota. Passe o mouse para ver o que ela diz do Steam Deck e clique para abrir a página do jogo no ProtonDB.

### Correções

- O filtro **Loja**, na lista, aparecia em branco ao abrir o app, em vez de "Todas".

## 1.1.0

### Melhorias

- O app agora se chama **Minha Estante**, porque os seus jogos não são mais só da Steam. A atualização troca o nome do app e dos atalhos; seus status, notas e configurações continuam os mesmos.
- **Uma lista só:** os jogos da Epic e da GOG agora aparecem na lista completa, junto com os da Steam, com um filtro por loja. O jogo que você tem em mais de uma aparece uma vez, como o da Steam, com o aviso "Também na Epic e na GOG".
- Os jogos da Epic e da GOG também aceitam status, nota e data, contam nas estatísticas como zerados ou abandonados e vão para a planilha. O app busca a duração deles no HowLongToBeat: na primeira vez, isso pode levar uns 15 minutos.

## 1.0.0

### Melhorias

- **Outras lojas:** seus jogos da Epic e da GOG numa seção própria, com busca, filtros e um aviso nos que você também tem na Steam. O app lê o que o Epic Games Launcher e o GOG Galaxy guardam neste computador, sem pedir senha.
- **Já tenho?** procura também na Epic e na GOG, para você não comprar de novo.
- **Steam Deck:** cada jogo da lista completa mostra a nota do ProtonDB, que diz como ele roda no Linux e no Steam Deck segundo quem joga neles. Dá para filtrar por "Roda bem", "Roda com problemas" e "Não roda", e a nota vai também na planilha. As notas chegam aos poucos, um jogo por segundo, e são consultadas de novo a cada mês.
- Os blocos dos jogos, em "O que jogo hoje?", "Quase lá" e nas sugestões, têm a arte do jogo ao fundo, a que a Steam já guarda no seu computador.

## 0.10.0

### Melhorias

- **Exportar para planilha**, na lista completa: um arquivo do Excel com os jogos da lista, com os filtros e a ordem que estiverem na tela. Leva status, nota, datas, horas, durações, Metacritic, estilo e a página de cada jogo na Steam.

### Correções

- O menu do alto cabe numa linha também em janelas um pouco menores.

## 0.9.1

### Melhorias

- **Preencher as datas com as da Steam**, em Suas estatísticas: os jogos que já estavam como “Zerei” ou “Abandonei” ganham de uma vez a data da última vez que você jogou, e entram no Ano a ano. As datas que você já pôs ficam como estão, e dá para desfazer.

### Correções

- A data da Steam não fica mais em jogos marcados como jogados em outro lugar, como no PS5. A data que você digitou continua.
- O campo da data é sempre dia/mês/ano, mesmo com o Windows em outro idioma.
- Apagar a data pelo teclado agora funciona.
- O menu do alto volta a caber numa linha quando há jogos novos.

## 0.9.0

### Melhorias

- **Quase lá**: os jogos que você começou na Steam e não terminou, com quanto já andou, quantas horas faltam e há quanto tempo estão parados. Dá para ver primeiro os que faltam menos ou os parados há mais tempo.

## 0.8.0

### Melhorias

- **Datas**: ao marcar “Zerei” ou “Abandonei”, o app guarda quando foi, usando a última vez que você jogou na Steam. Quem estava “Jogando” em outro lugar fica com a data de hoje. Dá para corrigir ou apagar em cada jogo.
- **Ano a ano**, em Suas estatísticas: quantos jogos você zerou e abandonou em cada ano.
- Na lista completa, um filtro para os zerados ou abandonados que estão sem data, e a ordem dos terminados por último.
- A revisão rápida mostra quando você jogou cada jogo pela última vez.

## 0.7.0

### Melhorias

- **Suas estatísticas**, no fim da página: jogos zerados e abandonados, horas de campanha zeradas e horas na Steam.
- Suas notas comparadas com as do Metacritic: se você é mais generoso ou mais exigente que a crítica, e os jogos em que vocês mais discordam.
- Quais estilos você leva até o fim, qual você mais larga e em quais passou mais horas.

## 0.6.6

### Correções

- Fechar o app no meio da busca de durações não perde mais nada: cada resultado é guardado na hora.
- Quando a pasta da Steam está incompleta, o app diz em português o que falta e o que fazer. Outros erros ao ler e gravar arquivos também aparecem em português.

## 0.6.5

### Melhorias

- **Configurações**, no alto da janela, reúne a conta e a pasta da Steam, a velocidade da busca de durações e a cópia de segurança. Ninguém mais precisa criar variáveis no Windows.
- As contas da Steam aparecem pelo nome, com quantos jogos cada uma já jogou. A tela abre sozinha quando falta escolher a conta ou a pasta.
- Na primeira vez, a biblioteca aparece logo, e as durações chegam aos poucos.
- A busca no HowLongToBeat fica mais lenta a cada recusa do site e, se ele não responder, para e guarda o que já achou.
- Os instaladores estão em português.

### Correções

- Com mais de uma conta no computador, o app às vezes não sabia qual usar, mesmo quando a Steam guardava a data do último login.
- Com o HowLongToBeat fora do ar, o app insistia por muito tempo, e as compras novas podiam demorar a aparecer.

## 0.6.4

### Melhorias

- A lista completa foi redesenhada: capas, colunas alinhadas, status e botões à direita, e filtros num painel.
- Quando nada combina com os filtros, a lista avisa.

### Correções

- Buscar ou filtrar na lista completa não mexe mais nas sugestões nem no mapa.
- Clicar num ponto do mapa sempre mostra o jogo na lista.

## 0.6.3

### Melhorias

- O app acha a duração de mais jogos: ignora o que a Steam acrescenta ao nome, como ano, edição, remaster e expansão. Os que não foram achados antes são procurados mais uma vez.

### Correções

- Um jogo não recebe mais a duração da continuação ou de outra versão, como "Resident Evil 4 (2005)" e o de 2023.
- Jogos multiplayer, como Helldivers 2, não são mais tratados como DLC. Eles também ficam fora das sugestões com limite de tempo.

## 0.6.2

### Correções

- "Já tenho?" reconhece nomes em português, como "The Last of Us Parte I".
- "Já tenho?" sugere o nome mais próximo, mesmo com palavras a mais no meio.
- O nome da cópia de segurança usa a data do computador. À noite, saía com a do dia seguinte.

## 0.6.1

### Correções

- "Já tenho?" acha jogos com o nome incompleto ou com número diferente, como "Witcher 3" e "Dark Souls 3".
- Ctrl+V abre "Já tenho?" mesmo com um filtro ou status selecionado.
- Datas, "Em breve" e avisos de desconto não viram mais jogos na lista colada.
- Dois jogos com o mesmo nome são conferidos, e não só um.
- O resumo de "Já tenho?" aparece inteiro na janela pequena.
- "Novos na estante" mostra a capa que chega depois do jogo.

## 0.6.0

### Melhorias

- **Já tenho?** confere uma lista copiada da loja da Steam e diz o que já está na sua biblioteca ou na da família.
- **Novos na estante** mostra os jogos que acabaram de chegar, para você dar um status.
- A biblioteca se atualiza sozinha quando a Steam grava algo novo.
- O alto da janela mostra de quando são os dados da Steam.

## 0.5.0

### Melhorias

- **Completar durações** passa pelos jogos sem duração, um por vez.

### Correções

- A busca de durações entende nomes com travessão, apóstrofo curvo, símbolos e palavras de edição.
- A faixa da revisão rápida some quando não há nada a revisar.

## 0.4.0

### Melhorias

- **Corrigir duração** troca um tempo errado ou ausente: você escolhe o jogo certo no HowLongToBeat ou digita as horas.
- O alto da janela mostra a versão do app.

## 0.3.0

### Melhorias

- **O que jogo hoje?** sugere três jogos para o tempo que você tem e explica por quê.
- **Revisão rápida** pergunta como ficou cada jogo que você já abriu.
- "Quero jogar" vale mais que as horas: um jogo aberto por dez minutos pode voltar às sugestões.

## 0.2.0

### Melhorias

- Status e nota para cada jogo, com o lugar onde você jogou.
- Cópia de segurança automática, exportar e importar.
- O app avisa quando há versão nova e a instala.
- A biblioteca se atualiza ao abrir.

## 0.1.0

### Melhorias

- Primeira versão do app para Windows: a sua biblioteca Steam por duração, nota e estilo, com o botão "Jogar na Steam".
