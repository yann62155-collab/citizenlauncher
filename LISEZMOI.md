# Citizen Launcher — CITIZEN & THE LAST DAY

Un seul launcher pour deux univers, chacun dans **sa propre instance** (mods, configs, resource packs, sauvegardes, logs et réglages Java séparés).

- **Joueurs** : `CitizenLauncher-Setup.exe` (dernière Release) → https://github.com/yann62155-collab/citizenlauncher/releases/latest/download/CitizenLauncher-Setup.exe
- **Admin** : panneau web des mods `http://mc312.boxtoplay.com:30110` (mod serveur `citizenmodsadmin`).

## Connexion Minecraft (sans Azure)

Le launcher utilise un moteur de jeu intégré, **Prism Launcher** (portable, téléchargé au premier clic sur Jouer dans `%APPDATA%\.citizen\prism`). Prism est déjà autorisé par Mojang : la connexion Microsoft officielle se fait dans sa fenêtre la première fois, puis plus jamais. Le mot de passe ne passe jamais par Citizen. Aucune application Azure à créer.

## Publier des mods (panneau 30110)

1. Mets `citizenmodsadmin-*.jar` (Release) dans le dossier `mods` du serveur CITIZEN par FTP, redémarre.
2. Le mot de passe est créé dans `config/citizenmodsadmin.properties` (lis-le par FTP).
3. Ouvre `http://mc312.boxtoplay.com:30110`, connecte-toi, choisis l'onglet **CITIZEN** ou **THE LAST DAY**, glisse les fichiers (Mods, Resource packs, Shaders, Configurations).
4. Chaque changement crée une nouvelle version : les joueurs la reçoivent au prochain « Jouer ». Les versions Minecraft/NeoForge se changent aussi dans le panneau ; « Forcer la mise à jour » ignore le réglage « mises à jour automatiques » des joueurs.

Les fichiers sont rangés sur le serveur dans `citizen-launcher/citizen/…` et `citizen-launcher/thelastday/…` : jamais mélangés. Un fichier retiré va dans `.corbeille`.
Pour CITIZEN, les mods du dossier `mods` du serveur (Citizen Updater, port 30022) sont aussi envoyés automatiquement.

## Configuration distante

`serveurs/launcher.json` (ce dépôt) : noms, adresses (celle de THE LAST DAY est à remplir), atouts affichés, actualités, annonce, version minimale du launcher. Modifie-le sur GitHub : les launchers le relisent au démarrage.

## Côté joueur

- Mises à jour : seuls les fichiers manquants/modifiés sont téléchargés (4 en parallèle, reprise après coupure, SHA-256).
- Rien de personnel n'est supprimé : un fichier remplacé ou retiré est sauvegardé dans `<instance>/minecraft/.citizen/sauvegardes`. « Version précédente » restaure la sauvegarde.
- « Mods en trop… » liste les mods ajoutés à la main et ne les met de côté qu'avec l'accord du joueur.
- Journal de chaque instance : `.citizen/journal.log` (bouton Journal).
- Paramètres par serveur : RAM, arguments JVM, Java, résolution, plein écran, mises à jour auto.
- « Installer sur un autre launcher » : l'ancien installateur (officiel, Prism, CurseForge, Modrinth…).

## Compilation

GitHub Actions (gratuit, dépôt public) : test du panneau, tests du launcher, test réel sous Windows (Java, NeoForge, Prism, deux instances), installateur NSIS, Release.

Polices : Inter, Cinzel, EB Garamond, Black Ops One (SIL OFL, `assets/fonts`). Illustrations : `outils/fond.py`, `outils/apocalypse.py`.

## Mettre à jour le launcher des joueurs

Dans le panneau (onglet **⟳ LAUNCHER**) :
- **Publier la dernière version GitHub** : récupère `CitizenLauncher.exe` de la dernière Release (chaque Release a le numéro `3.0.N`).
- ou **envoyer un CitizenLauncher.exe** avec son numéro de version.
- Coche **Obligatoire** pour que les joueurs ne puissent pas jouer sans mettre à jour.

Au démarrage, le launcher lit `http://mc312.boxtoplay.com:30110/launcher/latest.json`, télécharge la nouvelle version (vérifiée par SHA-256), remplace son exe et redémarre. Les jeux et mods des joueurs ne sont pas touchés. Les versions précédentes restent sur le serveur dans `citizen-launcher/_launcher/`.

## Actualités et annonces

Dans le panneau (onglet **📰 ACTUALITÉS**) : publie une actualité (serveur, type Info / Événement / Maintenance / Mise à jour, titre, texte) ou un **bandeau d'annonce** affiché en haut du launcher. Les launchers ouverts les reçoivent en moins d'une minute (lecture de `/launcher/news.json` toutes les 30 secondes).

## Version NeoForge par serveur

Dans `serveurs/launcher.json`, le champ `"neoforge"` d'un serveur impose sa version NeoForge
(exemple : THE LAST DAY en `21.1.267`). Il passe avant la version réglée dans le panneau.
Le serveur lui-même doit tourner sur la même version.

## Moteur de jeu invisible

Le joueur ne voit que le launcher Citizen :
- le jeu se lance sans console ni fenêtre intermédiaire, et le moteur se ferme avec le jeu ;
- la connexion Microsoft se lance depuis « Mon profil » (ou au premier clic sur JOUER) ;
  la fenêtre de connexion se referme seule dès que le compte est ajouté ;
- choix du compte et déconnexion se font dans « Mon profil » ;
- si le jeu plante, le launcher l'indique avec le nom du rapport de crash.
