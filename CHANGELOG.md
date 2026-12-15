# Changelog

## 1.0.3

### Novo
- Opção Instalar o Ligeirinho ao criar uma instância. O launcher escolhe a versão exata do mod para o seu Minecraft e converte a instância vanilla para Fabric quando precisa.
- Modo tester: ative a sua key em Configurações › Acesso de tester e abra a tela Testes para instalar as versões antecipadas, aprovar ou reportar um bug.
- Painel de administração para quem é administrador do servidor no Discord: enviar keys de tester por DM, revogar keys, ver quem está online, acompanhar os testes e publicar a versão aprovada.
- Campo único Ativar key em Configurações, que aceita keys de tester, premium e equipe.
- Selos da conta no perfil, com Premium e Beta.
- Aba Testes com checklist por item: Funcionando, Com bug ou Não funciona, com print e o log do jogo anexados.
- Painel de administração com as abas Testes, Keys, Online e Discord.

### Mudou
- Desvincular o Discord agora envia o token do vínculo.
- Os anúncios de versão no Discord marcam @everyone.

### Corrigido
- Ao vincular o Discord ou entrar com a conta Microsoft, o link de autorização aparece na tela com os botões Abrir no navegador e Copiar link, e o launcher avisa quando não consegue abrir o navegador.
- O vínculo com o Discord continua salvo depois de refeito, e o painel de administração deixa de pedir para vincular de novo.

## 1.0.2

### Novo
- Botão Modpacks na barra lateral para ver e instalar os modpacks.
- Tela de detalhes do mod, com descrição, galeria e versões. Ao voltar, a lista reabre no mesmo ponto em que você estava.
- Vínculo com o Discord: ao vincular a conta, você entra sozinho no servidor do Discord.
- As versões novas são anunciadas no Discord, no canal de atualizações e no canal do launcher, com os links de download.

## 1.0.1

### Corrigido
- O aviso do Ligeirinho Client agora diz quando o servidor de downloads está fora do ar, em vez de "sem internet". O jogo continua abrindo com a última versão baixada.
- Entrar na sessão de um amigo usa o mesmo caminho dos convites e da lista de servidores.

### Mudou
- Limpeza interna do launcher: código repetido virou funções únicas (avisos de progresso, comandos online, abrir pastas, atalhos, menu da bandeja e testes). Nada muda para o jogador.

## 1.0.0-beta.2

### Corrigido
- Os cosméticos não apareciam no boneco do launcher. Os arquivos agora são baixados pelo núcleo, sem bloqueio de CORS.
- As asas batiam rápido demais ao andar no jogo. O ritmo agora é constante e só a abertura aumenta ao andar.
- A prévia do launcher usa o mesmo ritmo das asas do jogo.

### Novo
- Os amigos mostram o modpack, o servidor (com logo) ou o singleplayer em que estão.
- O botão Entrar na sessão abre a instância compatível e conecta no servidor do amigo. Quando há várias instâncias, um seletor deixa escolher. Também é possível instalar o modpack na hora.
- Convites para jogar: convide um amigo online para o servidor em que você está. Ele recebe um aviso e, ao aceitar, o jogo aberto entra no servidor. O convite expira com o tempo.
- Os servidores mostram a logo no último servidor jogado, na lista e no Início, com cache para funcionar offline.
- Dá para editar o nome e o endereço de um servidor salvo e mudar a ordem da lista.
- A lista de servidores vazia ganha uma tela com o botão para adicionar o primeiro servidor.
- A porta dos servidores fica oculta.

### Mudou
- Remover/Cancelar e Ver amigos/Ver servidores agora são botões com ícone. A página de amigos ganhou um atalho para os servidores.
