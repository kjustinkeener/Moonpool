---
title: "Notas de versão do Moonpool e mudanças recentes"
description: "Veja o que mudou nas versões recentes do Moonpool, os requisitos para executá-lo e onde encontrar as notas de versão completas no GitHub."
---

As notas completas de cada versão estão na
[página de Releases](https://github.com/kjustinkeener/Moonpool/releases) do projeto. Esta ajuda é
distribuída dentro do Moonpool, então sempre descreve a versão que você usa. O Moonpool se atualiza
sozinho; veja [Atualização](/pt-br/data/updating/).

## 0.3.32

- Corrigido: o canto salvo podia ser esquecido se a janela se movesse com um botão do mouse ou a tecla Windows pressionados, por exemplo com Win+D. Agora só arrastar, redimensionar ou Win+setas o alteram.

## 0.3.31

- A janela se encaixa nas bordas da tela enquanto você a arrasta, lembra a borda ou o canto onde foi deixada e volta para lá após reiniciar ou redimensionar. Ela fica sempre inteira na tela.
- Corrigido: mostrar a janela pela bandeja podia movê-la para o centro e perder a posição salva.

## 0.3.30

- Corrigido: após atualizar ou instalar, os apps iniciados pelo Moonpool podiam herdar a pasta de dados do WebView2 dele, e apps WebView2 não abriam.

## 0.3.29

- Iniciar o Moonpool ao entrar: ajuste global e uma aba Início por app com atraso.
- Keep running: política de reinício (nunca, em falha, sempre) com atraso e limite, e verificações de saúde que reiniciam um app travado.
- Run when: agenda um app a cada N minutos ou em horários fixos; opcionalmente recupera uma execução perdida.
- Notificações na área de trabalho em caso de falha, verificação de saúde reprovada ou reinício desistido.
- Uma aba Histórico por app registra inícios, paradas, saídas, reinícios e eventos de saúde e persiste após reinícios.
- O painel de edição agora tem abas e busca.
- Nova configuração: linhas de rolagem do terminal (padrão 10.000).
- O servidor MCP pode ler o histórico e editar apps; list_apps mostra o estado de reinício e saúde.

## 0.3.28

- O apps.json agora lista cada app dentro do seu grupo. Arquivos antigos são convertidos automaticamente e o original é mantido como apps.json.pre-groups.
- Arraste o cabeçalho de um grupo na barra lateral para reordenar os grupos. Alt+Seta para cima e Alt+Seta para baixo fazem o mesmo pelo teclado.
- Os grupos podem ficar vazios. Use Novo grupo no menu da barra lateral e Excluir grupo em um grupo vazio.

## 0.3.27

- O botão de fechar do cartão de agradecimento agora aparece como um simples x.

## 0.3.26

- O aviso de atualização agora fica no topo da barra lateral e o cartão da estrela espera até ele sumir. O cartão da estrela aparece após 10 minutos de uso desde a inicialização, contando apenas o tempo com a janela visível.
- O cartão de agradecimento da estrela agora tem um botão para fechar.

## 0.3.23

- A mensagem do cartão da estrela agora é mais clara e fácil de ler.

## 0.3.22

- **Temas Star Supporter.** Um pequeno cartão pede uma vez uma estrela no GitHub. Quando você indica que deu uma, nove novos temas Star Supporter são desbloqueados no navegador de temas.
- O botão de lápis da linha foi removido. Renomear, Definir ícone e o resto estão no menu de clique direito, que agora tem ícones.

## 0.3.21

- **Status mais rápido.** Os ícones dos apps mudam assim que um app inicia ou para, parar um app web não espera mais cerca de um segundo e as verificações de status não ficam mais lentas a cada app web parado.
- O botão de iniciar, parar ou reiniciar que você clicou pulsa até a ação terminar.

## 0.3.20

- **Atualizações e instalações mais seguras.** Atualizar e desinstalar agem apenas na cópia instalada, uma atualização que falha é revertida e, se houver uma versão mais nova instalada, ela é oferecida para abrir em vez de ser sobrescrita.
- Sobre agora informa por que uma verificação de atualização ou instalação falhou.

## 0.3.19

- **Reinstalar funciona enquanto um servidor MCP do Moonpool está rodando.**
- O atalho vai para a sua Área de Trabalho real, mesmo se o OneDrive a tiver movido, e um atalho
  que não pode ser criado não interrompe mais a instalação.

## 0.3.18

- **A atualização não falha mais com "Acesso negado"** enquanto ainda roda um servidor MCP
  do Moonpool iniciado antes da atualização anterior.

## 0.3.17

- **Ajuda em 14 idiomas.** A ajuda abre no idioma do Moonpool: inglês, alemão, espanhol,
  francês, italiano, holandês, polonês, português do Brasil, russo, turco, japonês, coreano e
  chinês simplificado e tradicional.
- **Novos guias e páginas de suporte** sobre servidores de desenvolvimento, portas, início no
  login, agentes MCP, scripts Python e mensagens de erro comuns.
- **`mcpProcessName`.** Um padrão curinga para o nome do processo do servidor MCP de um app, para
  servidores que rodam com outro nome. Veja [mcpProcessName](/pt-br/apps/fields/#mcpprocessname).
- **O macOS não é mais suportado.** Não há builds para macOS. Nada muda no Windows e no Linux.

## 0.3.16

- **Vários Moonpools ao mesmo tempo.** O Moonpool instalado e qualquer número de cópias portáteis podem
  rodar lado a lado, uma por pasta, cada uma com seus próprios apps, ícone na bandeja e canal de
  controle. Veja [Modo portátil](/pt-br/data/portable-mode/#várias-cópias-ao-mesmo-tempo).
- **Navegador de temas.** 68 temas, cada um com uma prévia nas próprias cores. Veja
  [Temas, idioma e transparência](/pt-br/using/themes-and-language/).
- **Exemplos executáveis.** Um `apps.json` novo contém apps de exemplo que rodam do jeito que estão.
  Os painéis de exemplo agora ficam em uma pasta `dashboards/examples` de propriedade do app, que é
  atualizada com o Moonpool. Veja [Painéis de exemplo](/pt-br/getting-started/example-dashboards/).
- **Os erros do apps.json são exibidos.** Um banner sobre a barra lateral mostra o erro, e um
  Recarregar com falha mantém a última lista que carregou. Veja
  [Quando o apps.json tem um erro](/pt-br/using/hub-window/#quando-o-appsjson-tem-um-erro).
- **Canal de controle no Linux**, por meio de um socket Unix, além do verbo `list`. Veja
  [Verbos de controle](/pt-br/automation/control-verbs/).
- Sobre e o editor de apps acompanham em tempo real as mudanças de tema e idioma. O item de menu
  **Instalar o Moonpool…** fica oculto fora do Windows.

## 0.3.15

- Um app reiniciado mantém a saída anterior, com um separador "reiniciado" com data. Veja
  [Abas de terminal](/pt-br/using/terminal-tabs/#reiniciar).
- Cada app tem sua própria pasta `cli-output`, então a limpeza de logs nunca mexe nos logs de outro app.
- `killMode` e `stopCommand` estão no editor de apps. Veja
  [Parar e reiniciar](/pt-br/apps/stop-and-restart/).
- Os apps iniciados não herdam mais o perfil do WebView2 do próprio Moonpool.

## 0.3.14

- Os logs de sessão podem ser mantidos entre sessões, com um limite de tamanho por app. Veja
  [Logs](/pt-br/data/logs/).
- Botões Abrir e Copiar para as pastas de logs em Configurações.
- Correções na barra de título da janela de Ajuda.

## Requisitos

- Windows 10 ou 11 com WebView2 (veja [Windows](/pt-br/platforms/windows/)).
- Linux com WebKitGTK 4.1 e uma biblioteca AppIndicator (veja [Linux](/pt-br/platforms/linux/)).
