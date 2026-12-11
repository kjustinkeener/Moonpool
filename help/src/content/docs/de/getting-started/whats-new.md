---
title: "Moonpool-Versionshinweise und aktuelle Änderungen"
description: "Sehen Sie, was sich in den letzten Moonpool-Versionen geändert hat, welche Voraussetzungen zum Ausführen gelten und wo die vollständigen Versionshinweise auf GitHub stehen."
---

Die vollständigen Hinweise zu jeder Version stehen auf der
[Releases-Seite](https://github.com/kjustinkeener/Moonpool/releases) des Projekts. Diese Hilfe
wird in Moonpool mitgeliefert und beschreibt daher immer die Version, die Sie ausführen. Moonpool
aktualisiert sich selbst; siehe [Aktualisieren](/de/data/updating/).

## 0.3.32

- Behoben: Die gespeicherte Bildschirmecke konnte vergessen werden, wenn sich das Fenster bewegte, während eine Maustaste oder die Windows-Taste gedrückt war, etwa bei Win+D. Nur Ziehen, Größenändern oder Win+Pfeiltasten ändern sie jetzt.

## 0.3.31

- Das Fenster rastet beim Ziehen an den Bildschirmrändern ein, merkt sich den Rand oder die Ecke, an der Sie es ablegen, und kehrt nach einem Neustart oder einer Größenänderung dorthin zurück. Es bleibt vollständig auf dem Bildschirm.
- Behoben: Das Anzeigen des Fensters über den Infobereich konnte es in die Mitte verschieben und die gespeicherte Position verwerfen.

## 0.3.30

- Behoben: Nach einem Update oder einer Installation konnten von Moonpool gestartete Apps dessen WebView2-Datenordner erben, sodass WebView2-Apps nicht starteten.

## 0.3.29

- Moonpool beim Anmelden starten: globale Einstellung und pro App ein Start-Tab mit Verzögerung.
- Keep running: Neustart-Richtlinie (nie, bei Fehler, immer) mit Verzögerung und Limit sowie Health-Checks, die eine hängende App neu starten.
- Run when: App alle N Minuten oder zu festen Uhrzeiten starten; verpasste Läufe optional nachholen.
- Desktop-Benachrichtigungen bei Absturz, fehlgeschlagenem Health-Check oder aufgegebenem Neustart.
- Ein Verlauf-Tab pro App zeigt Starts, Stopps, Beendigungen, Neustarts und Health-Ereignisse und bleibt nach Neustarts erhalten.
- Das Bearbeiten-Fenster hat jetzt Tabs und eine Suche.
- Neue Einstellung: Terminal-Scrollback-Zeilen (Standard 10.000).
- Der MCP-Server kann den Verlauf lesen und Apps bearbeiten; list_apps zeigt Neustart- und Health-Status.

## 0.3.28

- apps.json führt jede App jetzt innerhalb ihrer Gruppe auf. Ältere Dateien werden automatisch umgewandelt, das Original bleibt als apps.json.pre-groups erhalten.
- Ziehen Sie eine Gruppenüberschrift in der Seitenleiste, um Gruppen umzusortieren. Alt+Hoch und Alt+Runter funktionieren auch per Tastatur.
- Gruppen dürfen leer sein. Verwenden Sie Neue Gruppe im Menü der Seitenleiste und Gruppe löschen bei einer leeren Gruppe.

## 0.3.27

- Die Schließen-Schaltfläche der Dankeskarte wird jetzt als schlichtes x angezeigt.

## 0.3.26

- Der Update-Hinweis steht jetzt oben in der Seitenleiste, und die Sternkarte wartet, bis er verschwunden ist. Die Sternkarte erscheint nach 10 Minuten Nutzung seit dem Start; es zählt nur die Zeit, in der das Fenster sichtbar ist.
- Die Dankeskarte der Sternaktion hat jetzt eine Schließen-Schaltfläche.

## 0.3.23

- Der Text der Sternkarte ist jetzt heller und besser lesbar.

## 0.3.22

- **Star-Supporter-Themes.** Eine kleine Karte bittet einmalig um einen GitHub-Stern. Sobald Sie angeben, einen vergeben zu haben, werden neun neue Star-Supporter-Themes im Theme-Browser freigeschaltet.
- Die Stift-Schaltfläche in der Zeile entfällt. Umbenennen, Symbol festlegen und mehr stehen im Kontextmenü, das jetzt Symbole hat.

## 0.3.21

- **Schnellere Statusanzeige.** App-Symbole ändern sich, sobald eine App startet oder stoppt, Stoppen einer Web-App wartet nicht mehr etwa eine Sekunde, und die Statusprüfung wird nicht mehr mit jeder gestoppten Web-App langsamer.
- Die angeklickte Schaltfläche zum Starten, Stoppen oder Neustarten pulsiert, bis die Aktion abgeschlossen ist.

## 0.3.20

- **Sicherere Updates und Installationen.** Update und Deinstallation wirken nur auf die installierte Kopie, ein fehlgeschlagenes Update wird zurückgerollt, und eine neuere installierte Moonpool-Version wird zum Öffnen angeboten, statt überschrieben zu werden.
- „Info“ nennt jetzt den Grund, warum eine Updateprüfung oder Installation fehlgeschlagen ist.

## 0.3.19

- **Neuinstallation funktioniert, während ein Moonpool-MCP-Server läuft.**
- Die Desktopverknüpfung landet auf Ihrem echten Desktop, auch wenn OneDrive ihn verschoben hat,
  und eine Verknüpfung, die sich nicht anlegen lässt, bricht die Installation nicht mehr ab.

## 0.3.18

- **Das Aktualisieren schlägt nicht mehr mit „Zugriff verweigert“ fehl**, wenn noch ein
  Moonpool-MCP-Server läuft, der vor dem letzten Update gestartet wurde.

## 0.3.17

- **Hilfe in 14 Sprachen.** Die Hilfe öffnet sich in der Sprache von Moonpool: Englisch,
  Deutsch, Spanisch, Französisch, Italienisch, Niederländisch, Polnisch, brasilianisches
  Portugiesisch, Russisch, Türkisch, Japanisch, Koreanisch sowie vereinfachtes und traditionelles
  Chinesisch.
- **Neue Anleitungen und Supportseiten** zu Entwicklungsservern, Ports, Start bei der Anmeldung,
  MCP-Agenten, Python-Skripten und häufigen Fehlermeldungen.
- **`mcpProcessName`.** Ein Platzhaltermuster für den Prozessnamen des MCP-Servers einer App,
  für Server, die unter einem anderen Namen laufen. Siehe [mcpProcessName](/de/apps/fields/#mcpprocessname).
- **macOS wird nicht mehr unterstützt.** Es gibt keine macOS-Builds mehr. Für Windows und Linux
  ändert sich nichts.

## 0.3.16

- **Mehrere Moonpools gleichzeitig.** Das installierte Moonpool und beliebig viele portable Kopien
  können nebeneinander laufen, eine pro Ordner, jeweils mit eigenen Apps, eigenem Symbol im
  Infobereich und eigenem Steuerkanal. Siehe [Portabler Modus](/de/data/portable-mode/#mehrere-kopien-gleichzeitig).
- **Design-Browser.** 68 Designs, jedes in seinen eigenen Farben vorab angezeigt. Siehe
  [Designs, Sprache und Transparenz](/de/using/themes-and-language/).
- **Lauffähige Beispiele.** Eine frische `apps.json` enthält Beispiel-Apps, die alle unverändert
  laufen. Die Beispiel-Dashboards liegen jetzt in einem App-eigenen Ordner `dashboards/examples`,
  der mit Moonpool aktualisiert wird. Siehe [Beispiel-Dashboards](/de/getting-started/example-dashboards/).
- **apps.json-Fehler werden angezeigt.** Ein Banner über der Seitenleiste zeigt den Fehler, und ein
  fehlgeschlagenes Neuladen behält die zuletzt geladene Liste. Siehe
  [Wenn apps.json einen Fehler enthält](/de/using/hub-window/#wenn-appsjson-einen-fehler-enthält).
- **Steuerkanal unter Linux** über einen Unix-Socket, plus das Verb `list`. Siehe
  [Steuerverben](/de/automation/control-verbs/).
- „Über“ und der App-Editor folgen Änderungen von Design und Sprache sofort. Der Menüpunkt
  **Moonpool installieren…** ist außerhalb von Windows ausgeblendet.

## 0.3.15

- Eine neu gestartete App behält ihre frühere Ausgabe, mit einer datierten Trennlinie „restarted“.
  Siehe [Terminal-Tabs](/de/using/terminal-tabs/#neu-starten).
- Jede App hat ihren eigenen Ordner `cli-output`, sodass das Bereinigen von Protokollen nie die
  Protokolle einer anderen App berührt.
- `killMode` und `stopCommand` sind im App-Editor verfügbar. Siehe
  [Stoppen und neu starten](/de/apps/stop-and-restart/).
- Gestartete Apps erben nicht mehr das eigene WebView2-Profil von Moonpool.

## 0.3.14

- Sitzungsprotokolle können zwischen Sitzungen behalten werden, mit einer Größenobergrenze pro App.
  Siehe [Protokolle](/de/data/logs/).
- Schaltflächen zum Öffnen und Kopieren der Protokollordner in den Einstellungen.
- Korrekturen an der Titelleiste des Hilfefensters.

## Voraussetzungen

- Windows 10 oder 11 mit WebView2 (siehe [Windows](/de/platforms/windows/)).
- Linux mit WebKitGTK 4.1 und einer AppIndicator-Bibliothek (siehe [Linux](/de/platforms/linux/)).
