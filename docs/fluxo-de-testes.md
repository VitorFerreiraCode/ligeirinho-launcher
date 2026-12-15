# Fluxo de testes

## Keys

- **tester**: libera o cargo de tester e o checklist da rodada.
- **dev**, **admin** e **owner**: ativam o cargo indicado para a conta.
- **premium_beta**: libera o premium durante o beta. Até 01/01/2027, todos
  podem usar essa key. Quem fizer login até essa data recebe premium vitalício
  e o selo Beta.
- **premium_vitalicio**: libera o premium vitalício.

O tester ativa a key no launcher, baixa a versão indicada e abre o checklist.
Para cada item, marca **Funcionando**, **Com bug** ou **Não funciona**. Pode
anexar um print; o launcher inclui o log automaticamente.

## Uma mudança por PR

Cada item do checklist tem uma branch e um PR próprios. Use a branch
`teste/<slug>` e a label `teste`. O título do PR deve ser o título do item; o
corpo descreve o que conferir. O setup cria as labels `teste` e
`precisa-corrigir`.

## Criar uma versão de teste

No repositório do produto, abra **Actions → Versão de teste → Run workflow**.
Informe uma versão como `1.0.4-tester.1`; no mod, o input não leva prefixo.
O workflow parte da `main`, incorpora os PRs com `teste` sem
`precisa-corrigir`, ajusta a versão e cria `tester/<versão>`. PRs com conflito
ficam de fora e aparecem no resumo do job. A tag anotada lista o resumo,
Minecraft e os títulos dos itens incluídos.

O release é publicado e o painel registra os itens, sem enviar aviso. O aviso
sai só no canal e só quando o dono pedir pelo painel.

## Aprovar e publicar

No painel, aprove ou reprove cada item. Reprovar aplica
`precisa-corrigir` e registra um comentário; o PR deixa de entrar na próxima
versão até a label ser removida. Aprovar faz merge squash na `main`.

Depois de aprovados os itens, use **Publicar versão estável** no painel e
informe a versão sem `-tester`. O workflow ajusta os arquivos de versão na
`main`, cria a tag estável nesse commit e publica. O anúncio acontece uma vez,
no fim da publicação.

## Token de publicação

`GITHUB_PUBLICAR_TOKEN` precisa das permissões **Contents: read/write**,
**Pull requests: read/write** e **Actions: write** nos repositórios
`ligeirinho-launcher` e `ligeirinho-client`. O token também precisa poder
acessar os PRs e disparar os workflows desses dois repositórios.
