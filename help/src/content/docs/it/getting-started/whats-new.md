---
title: "Note di rilascio di Moonpool e ultime novità"
description: "Scopri cosa è cambiato nelle ultime versioni di Moonpool, quali sono i requisiti per eseguirlo e dove trovare le note di rilascio complete su GitHub."
---

Le note complete di ogni versione sono nella
[pagina Releases](https://github.com/kjustinkeener/Moonpool/releases) del progetto. Questa guida
è inclusa in Moonpool, quindi descrive sempre la versione che esegui. Moonpool si aggiorna da
solo; vedi [Aggiornamenti](/it/data/updating/).

## 0.3.32

- Corretto: l’angolo salvato poteva andare perso se la finestra si spostava mentre era premuto un pulsante del mouse o il tasto Windows, per esempio con Win+D. Ora lo cambiano solo il trascinamento, il ridimensionamento o Win+frecce.

## 0.3.31

- La finestra si aggancia ai bordi dello schermo mentre la trascini, ricorda il bordo o l’angolo in cui la lasci e vi ritorna dopo un riavvio o un ridimensionamento. Resta interamente nello schermo.
- Corretto: mostrare la finestra dall’area di notifica poteva spostarla al centro e perdere la posizione salvata.

## 0.3.30

- Corretto: dopo un aggiornamento o un'installazione, le app avviate da Moonpool potevano ereditare la sua cartella dati WebView2 e le app WebView2 non si avviavano.

## 0.3.29

- Avvia Moonpool all'accesso: impostazione globale e una scheda Avvio per app con ritardo.
- Keep running: criterio di riavvio (mai, in caso di errore, sempre) con ritardo e limite, e controlli di salute che riavviano un'app bloccata.
- Run when: pianifica un'app ogni N minuti o a orari fissi; facoltativamente recupera un'esecuzione persa.
- Notifiche desktop per un crash, un controllo di salute fallito o un riavvio abbandonato.
- Una scheda Cronologia per app registra avvii, arresti, uscite, riavvii ed eventi di salute, e resta dopo i riavvii.
- Il pannello di modifica ora ha schede e ricerca.
- Nuova impostazione: righe di scorrimento del terminale (10.000 predefinite).
- Il server MCP può leggere la cronologia e modificare le app; list_apps mostra lo stato di riavvio e salute.

## 0.3.28

- apps.json ora elenca ogni app all'interno del suo gruppo. I file precedenti vengono convertiti automaticamente e l'originale resta come apps.json.pre-groups.
- Trascina l'intestazione di un gruppo nella barra laterale per riordinare i gruppi. Alt+Su e Alt+Giù fanno lo stesso da tastiera.
- I gruppi possono essere vuoti. Usa Nuovo gruppo nel menu della barra laterale ed Elimina gruppo su un gruppo vuoto.

## 0.3.27

- Il pulsante di chiusura della scheda di ringraziamento ora appare come una semplice x.

## 0.3.26

- L'avviso di aggiornamento ora è in alto nella barra laterale e la scheda della stella attende che scompaia. La scheda della stella compare dopo 10 minuti di utilizzo dall'avvio, contando solo il tempo in cui la finestra è visibile.
- La scheda di ringraziamento della stella ha un pulsante per chiuderla.

## 0.3.23

- Il messaggio della scheda della stella ora è più luminoso e più leggibile.

## 0.3.22

- **Temi Star Supporter.** Una piccola scheda chiede una sola volta una stella su GitHub. Dopo aver indicato di averla data, nove nuovi temi Star Supporter si sbloccano nel selettore dei temi.
- Il pulsante a matita della riga non c'è più. Rinomina, Imposta icona e il resto sono nel menu contestuale, che ora ha le icone.

## 0.3.21

- **Stato più rapido.** Le icone delle app cambiano appena un'app si avvia o si ferma, l'arresto di un'app web non attende più circa un secondo e i controlli di stato non rallentano più per ogni app web ferma.
- Il pulsante di avvio, arresto o riavvio su cui hai fatto clic pulsa finché l'azione non è completata.

## 0.3.20

- **Aggiornamenti e installazioni più sicuri.** Aggiornamento e disinstallazione agiscono solo sulla copia installata, un aggiornamento non riuscito viene annullato e, se è installata una versione più recente, viene offerta l'apertura invece di sovrascriverla.
- Informazioni ora indica perché un controllo degli aggiornamenti o un'installazione non è riuscito.

## 0.3.19

- **La reinstallazione funziona mentre è in esecuzione un server MCP di Moonpool.**
- Il collegamento va sul tuo vero Desktop, anche se OneDrive lo ha spostato, e un collegamento che
  non si riesce a creare non blocca più l'installazione.

## 0.3.18

- **L'aggiornamento non fallisce più con "Accesso negato"** mentre è ancora in esecuzione un
  server MCP di Moonpool avviato prima dell'aggiornamento precedente.

## 0.3.17

- **Guida in 14 lingue.** La guida si apre nella lingua di Moonpool: inglese, tedesco, spagnolo,
  francese, italiano, olandese, polacco, portoghese brasiliano, russo, turco, giapponese, coreano
  e cinese semplificato e tradizionale.
- **Nuove guide e pagine di supporto** su server di sviluppo, porte, avvio all'accesso, agenti
  MCP, script Python e messaggi di errore comuni.
- **`mcpProcessName`.** Un modello con caratteri jolly per il nome del processo del server MCP di
  un'app, per i server che girano con un altro nome. Vedi [mcpProcessName](/it/apps/fields/#mcpprocessname).
- **macOS non è più supportato.** Non ci sono build per macOS. Per Windows e Linux non cambia nulla.

## 0.3.16

- **Più Moonpool contemporaneamente.** Il Moonpool installato e un numero qualsiasi di copie
  portatili possono essere eseguiti fianco a fianco, uno per cartella, ciascuno con le proprie
  app, la propria icona nell'area di notifica e il proprio canale di controllo. Vedi
  [Modalità portatile](/it/data/portable-mode/#più-copie-contemporaneamente).
- **Browser dei temi.** 68 temi, ciascuno con un'anteprima nei propri colori. Vedi
  [Temi, lingua e trasparenza](/it/using/themes-and-language/).
- **Esempi eseguibili.** Un nuovo `apps.json` contiene app di esempio che funzionano tutte così
  come sono. Le dashboard di esempio ora si trovano in una cartella `dashboards/examples` di
  proprietà dell'app, che si aggiorna con Moonpool. Vedi
  [Dashboard di esempio](/it/getting-started/example-dashboards/).
- **Gli errori di apps.json vengono mostrati.** Un banner sopra la barra laterale mostra
  l'errore, e un Ricarica non riuscito mantiene l'ultimo elenco caricato. Vedi
  [Quando apps.json contiene un errore](/it/using/hub-window/#quando-appsjson-contiene-un-errore).
- **Canale di controllo su Linux**, tramite un socket Unix, più il verbo `list`. Vedi
  [Verbi di controllo](/it/automation/control-verbs/).
- La finestra Informazioni e l'editor delle app seguono in tempo reale i cambi di tema e di
  lingua. La voce di menu **Installa Moonpool...** è nascosta fuori da Windows.

## 0.3.15

- Un'app riavviata conserva l'output precedente, con un separatore «restarted» datato. Vedi
  [Schede del terminale](/it/using/terminal-tabs/#riavvia).
- Ogni app ha una propria cartella `cli-output`, quindi la pulizia dei registri non tocca mai i
  registri di un'altra app.
- `killMode` e `stopCommand` sono nell'editor delle app. Vedi
  [Arresto e riavvio](/it/apps/stop-and-restart/).
- Le app avviate non ereditano più il profilo WebView2 di Moonpool.

## 0.3.14

- I registri di sessione possono essere conservati tra una sessione e l'altra, con un limite di
  dimensione per app. Vedi [Registri](/it/data/logs/).
- Pulsanti per aprire e copiare le cartelle dei registri nelle Impostazioni.
- Correzioni alla barra del titolo della finestra della guida.

## Requisiti

- Windows 10 o 11 con WebView2 (vedi [Windows](/it/platforms/windows/)).
- Linux con WebKitGTK 4.1 e una libreria AppIndicator (vedi [Linux](/it/platforms/linux/)).
