---
title: "Informacje o wydaniach Moonpool i ostatnie zmiany"
description: "Zobacz, co zmieniło się w ostatnich wydaniach Moonpool, jakie są wymagania uruchomieniowe i gdzie znaleźć pełne informacje o wydaniach w serwisie GitHub."
---

Pełne informacje o każdym wydaniu znajdują się na [stronie Releases](https://github.com/kjustinkeener/Moonpool/releases)
projektu. Ta pomoc jest dostarczana wraz z Moonpool, więc zawsze opisuje używaną wersję. Moonpool
aktualizuje się samodzielnie; zob. [Aktualizacje](/pl/data/updating/).

## 0.3.32

- Naprawiono: zapisany róg ekranu mógł zostać zapomniany, gdy okno przesunęło się przy wciśniętym przycisku myszy lub klawiszu Windows, np. przy Win+D. Teraz zmienia go tylko przeciąganie, zmiana rozmiaru lub Win+strzałki.

## 0.3.31

- Okno przyciąga się do krawędzi ekranu podczas przeciągania, zapamiętuje krawędź lub róg, w którym je zostawisz, i wraca tam po ponownym uruchomieniu lub zmianie rozmiaru. Zawsze mieści się na ekranie.
- Naprawiono: pokazanie okna z zasobnika mogło przenieść je na środek i utracić zapisaną pozycję.

## 0.3.30

- Naprawiono: po aktualizacji lub instalacji aplikacje uruchamiane przez Moonpool mogły dziedziczyć jego folder danych WebView2, przez co aplikacje WebView2 nie startowały.

## 0.3.29

- Uruchamianie Moonpool przy logowaniu: ustawienie globalne i karta Start dla każdej aplikacji z opóźnieniem.
- Keep running: zasady restartu (nigdy, po błędzie, zawsze) z opóźnieniem i limitem oraz kontrole stanu restartujące zawieszoną aplikację.
- Run when: harmonogram co N minut lub o stałych godzinach; opcjonalnie nadrabia pominięte uruchomienie.
- Powiadomienia na pulpicie o awarii, nieudanej kontroli stanu lub zarzuconym restarcie.
- Karta Historia każdej aplikacji zapisuje starty, zatrzymania, zakończenia, restarty i zdarzenia stanu i przetrwa restart.
- Panel edycji ma teraz karty i wyszukiwanie.
- Nowe ustawienie: liczba linii przewijania terminala (domyślnie 10 000).
- Serwer MCP może czytać historię i edytować aplikacje; list_apps pokazuje stan restartów i zdrowia.

## 0.3.28

- apps.json wymienia teraz każdą aplikację wewnątrz jej grupy. Starsze pliki są konwertowane automatycznie, a oryginał zostaje jako apps.json.pre-groups.
- Przeciągnij nagłówek grupy na pasku bocznym, aby zmienić kolejność grup. Alt+Strzałka w górę i Alt+Strzałka w dół działają tak samo z klawiatury.
- Grupy mogą być puste. Użyj Nowa grupa w menu paska bocznego oraz Usuń grupę przy pustej grupie.

## 0.3.27

- Przycisk zamykania karty z podziękowaniem wyświetla się teraz jako zwykły x.

## 0.3.26

- Powiadomienie o aktualizacji jest teraz na górze paska bocznego, a karta z gwiazdką czeka, aż zniknie. Karta z gwiazdką pojawia się po 10 minutach używania od uruchomienia; liczy się tylko czas, gdy okno jest widoczne.
- Karta z podziękowaniem za gwiazdkę ma teraz przycisk zamykania.

## 0.3.23

- Tekst na karcie z gwiazdką jest teraz jaśniejszy i łatwiejszy do odczytania.

## 0.3.22

- **Motywy Star Supporter.** Mała karta jednorazowo prosi o gwiazdkę na GitHubie. Gdy zaznaczysz, że ją dałeś, w przeglądarce motywów odblokuje się dziewięć nowych motywów Star Supporter.
- Przycisk ołówka w wierszu zniknął. Zmiana nazwy, Ustaw ikonę i reszta są w menu kontekstowym, które ma teraz ikony.

## 0.3.21

- **Szybszy stan.** Ikony aplikacji zmieniają się, gdy tylko aplikacja się uruchomi lub zatrzyma, zatrzymanie aplikacji webowej nie czeka już około sekundy, a sprawdzanie stanu nie zwalnia już z każdą zatrzymaną aplikacją webową.
- Kliknięty przycisk uruchomienia, zatrzymania lub ponownego uruchomienia pulsuje, dopóki akcja się nie zakończy.

## 0.3.20

- **Bezpieczniejsze aktualizacje i instalacje.** Aktualizacja i odinstalowanie działają tylko na zainstalowanej kopii, nieudana aktualizacja jest cofana, a nowsza zainstalowana wersja Moonpool jest proponowana do otwarcia zamiast nadpisania.
- „Informacje” podaje teraz przyczynę niepowodzenia sprawdzania aktualizacji lub instalacji.

## 0.3.19

- **Ponowna instalacja działa, gdy działa serwer MCP Moonpool.**
- Skrót trafia na prawdziwy pulpit, także przeniesiony przez OneDrive, a skrót, którego nie da się
  utworzyć, nie przerywa już instalacji.

## 0.3.18

- **Aktualizacja nie kończy się już błędem „Odmowa dostępu”**, gdy nadal działa serwer MCP
  Moonpool uruchomiony przed poprzednią aktualizacją.

## 0.3.17

- **Pomoc w 14 językach.** Pomoc otwiera się w języku Moonpool: angielskim, niemieckim,
  hiszpańskim, francuskim, włoskim, niderlandzkim, polskim, portugalskim (Brazylia), rosyjskim,
  tureckim, japońskim, koreańskim oraz chińskim uproszczonym i tradycyjnym.
- **Nowe poradniki i strony pomocy** o serwerach deweloperskich, portach, uruchamianiu przy
  logowaniu, agentach MCP, skryptach Pythona i typowych komunikatach o błędach.
- **`mcpProcessName`.** Wzorzec z symbolami wieloznacznymi dla nazwy procesu serwera MCP
  aplikacji, dla serwerów działających pod inną nazwą. Zobacz [mcpProcessName](/pl/apps/fields/#mcpprocessname).
- **macOS nie jest już obsługiwany.** Nie ma wersji na macOS. Dla Windows i Linuksa nic się
  nie zmienia.

## 0.3.16

- **Kilka kopii Moonpool jednocześnie.** Zainstalowany Moonpool i dowolna liczba kopii przenośnych
  mogą działać obok siebie, po jednej na folder, każda z własnymi aplikacjami, ikoną w zasobniku i
  kanałem sterowania. Zob. [Tryb przenośny](/pl/data/portable-mode/#kilka-kopii-naraz).
- **Przeglądarka motywów.** 68 motywów, każdy z podglądem we własnych kolorach. Zob.
  [Motywy, język i przezroczystość](/pl/using/themes-and-language/).
- **Przykłady, które działają.** Nowy `apps.json` zawiera przykładowe aplikacje, które wszystkie
  działają bez zmian. Przykładowe pulpity znajdują się teraz w należącym do aplikacji folderze
  `dashboards/examples`, który jest aktualizowany razem z Moonpool. Zob.
  [Przykładowe pulpity](/pl/getting-started/example-dashboards/).
- **Błędy apps.json są pokazywane.** Baner nad paskiem bocznym wyświetla błąd, a nieudane
  odświeżenie zachowuje ostatnią listę, która została wczytana. Zob.
  [Gdy apps.json zawiera błąd](/pl/using/hub-window/#gdy-appsjson-zawiera-błąd).
- **Kanał sterowania w systemie Linux**, przez gniazdo Unix, oraz polecenie `list`. Zob.
  [Polecenia sterujące](/pl/automation/control-verbs/).
- Okno O programie i edytor aplikacji na bieżąco reagują na zmiany motywu i języka. Pozycja menu
  **Zainstaluj Moonpool...** jest ukryta poza systemem Windows.

## 0.3.15

- Ponownie uruchomiona aplikacja zachowuje wcześniejsze wyjście, z datowanym separatorem
  „restarted”. Zob. [Karty terminala](/pl/using/terminal-tabs/#restart).
- Każda aplikacja ma własny folder `cli-output`, więc przycinanie dzienników nigdy nie dotyka
  dzienników innej aplikacji.
- `killMode` i `stopCommand` są dostępne w edytorze aplikacji. Zob.
  [Zatrzymywanie i ponowne uruchamianie](/pl/apps/stop-and-restart/).
- Uruchamiane aplikacje nie dziedziczą już własnego profilu WebView2 Moonpool.

## 0.3.14

- Dzienniki sesji mogą być zachowywane między sesjami, z limitem rozmiaru na aplikację. Zob.
  [Dzienniki](/pl/data/logs/).
- Przyciski Otwórz i Kopiuj dla folderów dzienników w Ustawieniach.
- Poprawki paska tytułu okna Pomocy.

## Wymagania

- Windows 10 lub 11 z WebView2 (zob. [Windows](/pl/platforms/windows/)).
- Linux z WebKitGTK 4.1 i biblioteką AppIndicator (zob. [Linux](/pl/platforms/linux/)).
