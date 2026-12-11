---
title: "Notes de version de Moonpool et changements récents"
description: "Découvrez ce qui a changé dans les dernières versions de Moonpool, la configuration requise et où trouver les notes de version complètes sur GitHub."
---

Les notes complètes de chaque version se trouvent sur la
[page des versions](https://github.com/kjustinkeener/Moonpool/releases) du projet. Cette aide
est livrée dans Moonpool : elle décrit donc toujours la version que vous utilisez. Moonpool se
met à jour tout seul ; voir [Mises à jour](/fr/data/updating/).

## 0.3.32

- Corrigé : le coin mémorisé pouvait être oublié si la fenêtre bougeait pendant qu’un bouton de souris ou la touche Windows était enfoncé, par exemple avec Win+D. Seuls le glissement, le redimensionnement ou Win+flèches le modifient désormais.

## 0.3.31

- La fenêtre s’aimante aux bords de l’écran pendant que vous la faites glisser, retient le bord ou le coin où vous la laissez et y revient après un redémarrage ou un redimensionnement. Elle reste entièrement à l’écran.
- Corrigé : afficher la fenêtre depuis la zone de notification pouvait la recentrer et perdre la position enregistrée.

## 0.3.30

- Corrigé : après une mise à jour ou une installation, les applications lancées par Moonpool pouvaient hériter de son dossier de données WebView2, et les applications WebView2 ne démarraient pas.

## 0.3.29

- Lancer Moonpool à l'ouverture de session : réglage global et onglet Démarrage par app avec délai.
- Keep running : politique de redémarrage (jamais, en cas d'échec, toujours) avec délai et limite, et contrôles de santé qui relancent une app bloquée.
- Run when : planifie une app toutes les N minutes ou à heures fixes ; rattrape en option une exécution manquée.
- Notifications de bureau lors d'un plantage, d'un contrôle de santé échoué ou d'un redémarrage abandonné.
- Un onglet Historique par app consigne démarrages, arrêts, sorties, redémarrages et événements de santé, et survit aux redémarrages.
- Le panneau de modification a maintenant des onglets et une recherche.
- Nouveau réglage : lignes de défilement du terminal (10 000 par défaut).
- Le serveur MCP peut lire l'historique et modifier les apps ; list_apps affiche l'état de redémarrage et de santé.

## 0.3.28

- apps.json liste désormais chaque app dans son groupe. Les anciens fichiers sont convertis automatiquement et l'original est conservé sous apps.json.pre-groups.
- Faites glisser l'en-tête d'un groupe dans la barre latérale pour réorganiser les groupes. Alt+Haut et Alt+Bas font de même au clavier.
- Les groupes peuvent être vides. Utilisez Nouveau groupe dans le menu de la barre latérale et Supprimer le groupe sur un groupe vide.

## 0.3.27

- Le bouton de fermeture de la carte de remerciement s'affiche maintenant comme un simple x.

## 0.3.26

- L'avis de mise à jour s'affiche maintenant en haut de la barre latérale, et la carte étoile attend qu'il disparaisse. La carte étoile apparaît après 10 minutes d'utilisation depuis le lancement, en ne comptant que le temps où la fenêtre est affichée.
- La carte de remerciement de l'étoile a maintenant un bouton de fermeture.

## 0.3.23

- Le message de la carte étoile est maintenant plus lumineux et plus lisible.

## 0.3.22

- **Thèmes Star Supporter.** Une petite carte demande une seule fois une étoile GitHub. Une fois que vous indiquez en avoir mis une, neuf nouveaux thèmes Star Supporter se débloquent dans le navigateur de thèmes.
- Le bouton crayon de la ligne a disparu. Renommer, Définir l'icône et le reste sont dans le menu contextuel, qui a maintenant des icônes.

## 0.3.21

- **État plus rapide.** Les icônes des apps changent dès qu'une app démarre ou s'arrête, l'arrêt d'une app web n'attend plus environ une seconde, et les vérifications d'état ne ralentissent plus pour chaque app web arrêtée.
- Le bouton de lancement, d'arrêt ou de redémarrage sur lequel vous avez cliqué pulse jusqu'à la fin de l'action.

## 0.3.20

- **Mises à jour et installations plus sûres.** La mise à jour et la désinstallation n'agissent que sur la copie installée, une mise à jour qui échoue est annulée, et une version plus récente déjà installée est proposée à l'ouverture au lieu d'être écrasée.
- « À propos » indique maintenant pourquoi une vérification de mise à jour ou une installation a échoué.

## 0.3.19

- **La réinstallation fonctionne pendant qu'un serveur MCP de Moonpool tourne.**
- Le raccourci arrive sur votre vrai Bureau, même déplacé par OneDrive, et un raccourci impossible
  à créer n'arrête plus l'installation.

## 0.3.18

- **La mise à jour n'échoue plus avec « Accès refusé »** lorsqu'un serveur MCP de Moonpool
  lancé avant la mise à jour précédente tourne encore.

## 0.3.17

- **Aide en 14 langues.** L'aide s'ouvre dans la langue de Moonpool : anglais, allemand,
  espagnol, français, italien, néerlandais, polonais, portugais du Brésil, russe, turc, japonais,
  coréen, et chinois simplifié et traditionnel.
- **Nouveaux guides et pages d'assistance** sur les serveurs de développement, les ports, le
  démarrage à l'ouverture de session, les agents MCP, les scripts Python et les messages d'erreur
  courants.
- **`mcpProcessName`.** Un motif générique pour le nom de processus du serveur MCP d'une app,
  pour les serveurs qui tournent sous un autre nom. Voir [mcpProcessName](/fr/apps/fields/#mcpprocessname).
- **macOS n'est plus pris en charge.** Il n'y a plus de version macOS. Rien ne change pour
  Windows et Linux.

## 0.3.16

- **Plusieurs Moonpool à la fois.** Le Moonpool installé et un nombre quelconque de copies
  portables peuvent s'exécuter côte à côte, une par dossier, chacune avec ses propres apps,
  son icône dans la zone de notification et son canal de contrôle. Voir
  [Mode portable](/fr/data/portable-mode/#plusieurs-copies-à-la-fois).
- **Navigateur de thèmes.** 68 thèmes, chacun prévisualisé dans ses propres couleurs. Voir
  [Thèmes, langue et transparence](/fr/using/themes-and-language/).
- **Exemples exécutables.** Un `apps.json` neuf contient des apps d'exemple qui fonctionnent
  toutes telles quelles. Les tableaux de bord d'exemple se trouvent désormais dans un dossier
  `dashboards/examples` géré par l'app, mis à jour avec Moonpool. Voir
  [Tableaux de bord d'exemple](/fr/getting-started/example-dashboards/).
- **Les erreurs d'apps.json sont affichées.** Un bandeau au-dessus de la barre latérale montre
  l'erreur, et un rechargement échoué conserve la dernière liste chargée. Voir
  [Quand apps.json contient une erreur](/fr/using/hub-window/#quand-appsjson-contient-une-erreur).
- **Canal de contrôle sous Linux**, via un socket Unix, plus le verbe `list`. Voir
  [Verbes de contrôle](/fr/automation/control-verbs/).
- La fenêtre À propos et l'éditeur d'app suivent en direct les changements de thème et de
  langue. L'élément de menu **Installer Moonpool…** est masqué hors Windows.

## 0.3.15

- Une app redémarrée conserve sa sortie précédente, avec un séparateur daté « restarted ». Voir
  [Onglets de terminal](/fr/using/terminal-tabs/#restart).
- Chaque app a son propre dossier `cli-output`, de sorte que l'élagage des journaux ne touche
  jamais ceux d'une autre app.
- `killMode` et `stopCommand` sont dans l'éditeur d'app. Voir
  [Arrêt et redémarrage](/fr/apps/stop-and-restart/).
- Les apps lancées n'héritent plus du profil WebView2 propre à Moonpool.

## 0.3.14

- Les journaux de session peuvent être conservés entre les sessions, avec un plafond de taille
  par app. Voir [Journaux](/fr/data/logs/).
- Boutons pour ouvrir et copier le chemin des dossiers de journaux dans les Paramètres.
- Corrections de la barre de titre de la fenêtre d'aide.

## Configuration requise

- Windows 10 ou 11 avec WebView2 (voir [Windows](/fr/platforms/windows/)).
- Linux avec WebKitGTK 4.1 et une bibliothèque AppIndicator (voir [Linux](/fr/platforms/linux/)).
