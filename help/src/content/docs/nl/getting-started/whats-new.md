---
title: "Moonpool-releasenotities en recente wijzigingen"
description: "Bekijk wat er is gewijzigd in recente Moonpool-releases, de vereisten om het te gebruiken en waar je de volledige releasenotities op GitHub vindt."
---

De volledige notities van elke release staan op de
[Releases-pagina](https://github.com/kjustinkeener/Moonpool/releases) van het project. Deze
help wordt met Moonpool meegeleverd en beschrijft dus altijd de versie die je gebruikt.
Moonpool werkt zichzelf bij; zie [Bijwerken](/nl/data/updating/).

## 0.3.32

- Opgelost: de opgeslagen schermhoek kon vergeten worden als het venster bewoog terwijl een muisknop of de Windows-toets was ingedrukt, bijvoorbeeld bij Win+D. Alleen slepen, formaat wijzigen of Win+pijltoetsen veranderen die nu.

## 0.3.31

- Het venster klikt tijdens het slepen vast aan de schermranden, onthoudt de rand of hoek waar je het neerzet en keert daar terug na een herstart of formaatwijziging. Het blijft volledig binnen het scherm.
- Opgelost: het venster tonen vanuit het systeemvak kon het naar het midden verplaatsen, waardoor de opgeslagen positie verloren ging.

## 0.3.30

- Opgelost: na bijwerken of installeren konden door Moonpool gestarte apps de WebView2-gegevensmap ervan overnemen, waardoor WebView2-apps niet startten.

## 0.3.29

- Moonpool starten bij inloggen: een algemene instelling en per app een Start-tab met vertraging.
- Keep running: herstartbeleid (nooit, bij fout, altijd) met vertraging en limiet, en gezondheidscontroles die een vastgelopen app herstarten.
- Run when: plan een app elke N minuten of op vaste tijden; haal desgewenst een gemiste run in.
- Bureaubladmeldingen bij een crash, mislukte gezondheidscontrole of opgegeven herstart.
- Een Geschiedenis-tab per app legt starts, stops, afsluitingen, herstarts en gezondheidsgebeurtenissen vast en blijft na herstarts behouden.
- Het bewerkpaneel heeft nu tabs en zoeken.
- Nieuwe instelling: scrollbackregels van de terminal (standaard 10.000).
- De MCP-server kan de geschiedenis lezen en apps bewerken; list_apps toont herstart- en gezondheidsstatus.

## 0.3.28

- apps.json zet elke app nu binnen zijn groep. Oudere bestanden worden automatisch omgezet en het origineel blijft bewaard als apps.json.pre-groups.
- Sleep een groepskop in de zijbalk om groepen te herordenen. Alt+Omhoog en Alt+Omlaag doen hetzelfde met het toetsenbord.
- Groepen mogen leeg zijn. Gebruik Nieuwe groep in het zijbalkmenu en Groep verwijderen bij een lege groep.

## 0.3.27

- De sluitknop van de bedankkaart wordt nu als een gewone x getoond.

## 0.3.26

- De updatemelding staat nu bovenaan de zijbalk en de sterkaart wacht tot die verdwenen is. De sterkaart verschijnt na 10 minuten gebruik sinds het opstarten, waarbij alleen de tijd telt dat het venster zichtbaar is.
- De bedankkaart van de ster heeft nu een sluitknop.

## 0.3.23

- De tekst op de sterkaart is nu helderder en beter leesbaar.

## 0.3.22

- **Star Supporter-thema's.** Een kleine kaart vraagt eenmalig om een GitHub-ster. Zodra u aangeeft er een te hebben gegeven, worden negen nieuwe Star Supporter-thema's ontgrendeld in de themabrowser.
- De potloodknop in de rij is weg. Hernoemen, Pictogram instellen en de rest staan in het rechtsklikmenu, dat nu pictogrammen heeft.

## 0.3.21

- **Snellere status.** App-pictogrammen veranderen zodra een app start of stopt, Stoppen van een web-app wacht niet langer ongeveer een seconde, en statuscontroles worden niet meer trager voor elke gestopte web-app.
- De knop voor starten, stoppen of herstarten waarop je klikte pulseert tot de actie klaar is.

## 0.3.20

- **Veiligere updates en installaties.** Updaten en verwijderen werken alleen op het geïnstalleerde exemplaar, een mislukte update wordt teruggedraaid en een nieuwere geïnstalleerde Moonpool wordt aangeboden om te openen in plaats van overschreven te worden.
- Info vermeldt nu waarom een updatecontrole of installatie mislukte.

## 0.3.19

- **Opnieuw installeren werkt terwijl een Moonpool-MCP-server draait.**
- De snelkoppeling komt op je echte bureaublad, ook als OneDrive het heeft verplaatst, en een
  snelkoppeling die niet lukt, stopt de installatie niet meer.

## 0.3.18

- **Bijwerken mislukt niet meer met "Toegang geweigerd"** terwijl een Moonpool-MCP-server
  draait die vóór de vorige update is gestart.

## 0.3.17

- **Help in 14 talen.** De help opent in de taal van Moonpool: Engels, Duits, Spaans, Frans,
  Italiaans, Nederlands, Pools, Braziliaans-Portugees, Russisch, Turks, Japans, Koreaans en
  vereenvoudigd en traditioneel Chinees.
- **Nieuwe handleidingen en ondersteuningspagina's** over ontwikkelservers, poorten, starten bij
  aanmelden, MCP-agents, Python-scripts en veelvoorkomende foutmeldingen.
- **`mcpProcessName`.** Een jokertekenpatroon voor de procesnaam van de MCP-server van een app,
  voor servers die onder een andere naam draaien. Zie [mcpProcessName](/nl/apps/fields/#mcpprocessname).
- **macOS wordt niet meer ondersteund.** Er zijn geen macOS-builds meer. Voor Windows en Linux
  verandert er niets.

## 0.3.16

- **Meerdere Moonpools tegelijk.** De geïnstalleerde Moonpool en een willekeurig aantal
  draagbare kopieën kunnen naast elkaar draaien, één per map, elk met eigen apps,
  systeemvakpictogram en besturingskanaal. Zie
  [Draagbare modus](/nl/data/portable-mode/#meerdere-kopieën-tegelijk).
- **Themabrowser.** 68 thema's, elk bekeken in de eigen kleuren. Zie
  [Thema's, taal en transparantie](/nl/using/themes-and-language/).
- **Uitvoerbare voorbeelden.** Een nieuwe `apps.json` bevat voorbeeld-apps die allemaal
  werken zoals ze zijn. De voorbeelddashboards staan nu in een map `dashboards/examples`
  die van de app is en met Moonpool wordt bijgewerkt. Zie
  [Voorbeelddashboards](/nl/getting-started/example-dashboards/).
- **Fouten in apps.json worden getoond.** Een banner boven de zijbalk toont de fout en een
  mislukte Opnieuw laden behoudt de laatst geladen lijst. Zie
  [Wanneer apps.json een fout bevat](/nl/using/hub-window/#wanneer-appsjson-een-fout-bevat).
- **Besturingskanaal op Linux**, via een Unix-socket, plus het werkwoord `list`. Zie
  [Besturingswerkwoorden](/nl/automation/control-verbs/).
- Over en de app-editor volgen wijzigingen van thema en taal live. Het menu-item
  **Moonpool installeren…** wordt buiten Windows verborgen.

## 0.3.15

- Een herstarte app behoudt de eerdere uitvoer, met een gedateerde scheidingslijn
  "restarted". Zie [Terminaltabbladen](/nl/using/terminal-tabs/#herstarten).
- Elke app heeft een eigen map `cli-output`, zodat het opschonen van logs nooit de logs van
  een andere app raakt.
- `killMode` en `stopCommand` staan in de app-editor. Zie
  [Stoppen en herstarten](/nl/apps/stop-and-restart/).
- Gestarte apps erven het eigen WebView2-profiel van Moonpool niet meer.

## 0.3.14

- Sessielogs kunnen tussen sessies worden bewaard, met een maximale grootte per app. Zie
  [Logs](/nl/data/logs/).
- Knoppen om de logmappen in Instellingen te openen en het pad te kopiëren.
- Verbeteringen aan de titelbalk van het Help-venster.

## Vereisten

- Windows 10 of 11 met WebView2 (zie [Windows](/nl/platforms/windows/)).
- Linux met WebKitGTK 4.1 en een AppIndicator-bibliotheek (zie [Linux](/nl/platforms/linux/)).
