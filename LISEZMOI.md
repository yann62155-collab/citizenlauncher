# Citizen — Launcher + Installateur

Deux programmes Windows écrits en Rust, compilés par GitHub Actions :

| Fichier | Rôle |
|---|---|
| `CitizenInstaller.exe` | Détecte les launchers du PC et installe Citizen (Minecraft 1.21.1, NeoForge 21.1.215, Citizen Updater, serveur dans la liste). |
| `CitizenLauncher.exe` | Launcher Citizen : connexion Microsoft, compte Citizen, Java 21 automatique, bouton JOUER qui rejoint `mc312.boxtoplay.com:26861`. |

## Ce que fait l'installateur selon le launcher

| Launcher | Résultat |
|---|---|
| Launcher Citizen | Installé dans `%LOCALAPPDATA%\Programs\Citizen` + raccourci Bureau et menu Démarrer. |
| Launcher officiel | NeoForge installé + profil « Citizen » (dossier `%APPDATA%\.citizen\officiel`). Fermer le launcher avant. |
| Prism / PolyMC / PollyMC | Instance « Citizen » créée, connexion auto au serveur. |
| CurseForge, GDLauncher, ATLauncher | `Citizen.zip` créé sur le Bureau → « Importer » dans le launcher. |
| Modrinth App | `Citizen.mrpack` créé et ouvert dans Modrinth App. |
| AZ Launcher | Détecté, mais incompatible avec NeoForge : le joueur est redirigé vers le Launcher Citizen. |

Aucun compte n'est demandé pour installer : l'installateur propose d'abord le launcher que le joueur a déjà. Dans le Launcher Citizen, le bouton **Installer Citizen sur mon launcher** (ou **Mon launcher**, ou `CitizenLauncher.exe --mon-launcher`) fait la même chose sans se connecter.

Dans tous les cas, seul **Citizen Updater** est installé : il télécharge ensuite tous les mods du serveur.

## 1. Mettre le code sur GitHub

1. Crée le dépôt public `yann62155-collab/citizenlauncher`.
2. Envoie tout le contenu de ce dossier (avec le dossier caché `.github`).
3. GitHub Actions compile, fait un test d'installation complet sur Windows, puis publie une **Release** avec `CitizenLauncher.exe`, `CitizenInstaller.exe` et `citizen-site.zip`.

## 2. Connexion Microsoft (obligatoire, à faire une fois)

Mojang exige que chaque launcher ait sa propre application approuvée :

1. Va sur https://portal.azure.com → **Microsoft Entra ID** → **Inscriptions d'applications** → **Nouvelle inscription**.
   - Nom : `Citizen Launcher` ; type de compte : **comptes Microsoft personnels uniquement**.
2. Dans l'application : **Authentification** → **Ajouter une plateforme** → *Applications mobiles et de bureau* → coche `https://login.microsoftonline.com/common/oauth2/nativeclient`, puis **Autoriser les flux de clients publics : Oui**.
3. Copie l'**ID d'application (client)**.
4. Demande l'accès à l'API Minecraft avec ce formulaire Mojang : https://aka.ms/mce-reviewappid (quelques jours d'attente).
5. Une fois accepté, mets l'ID dans `src/config.rs` → `MS_CLIENT_ID`, puis envoie sur GitHub.

Tant que ce n'est pas fait, le launcher affiche « Connexion Microsoft pas encore configurée ». L'installateur, lui, marche déjà.

## 3. Comptes Citizen sur citizenrp.fr

Dans `citizen-site.zip` (ou le dossier `site/`) :

```
register/index.php          → https://citizenrp.fr/register
api/launcher/index.php      → https://citizenrp.fr/api/launcher/
citizen-comptes/            → base des comptes (protégée par .htaccess)
```

1. Envoie ces 3 dossiers par FTP à la racine de ton site (à côté de `index.html`).
2. Ouvre `citizen-comptes/config.php` et change `server_key`.
3. Par défaut la base est un fichier SQLite (rien à créer). Si l'hébergement n'a pas SQLite, mets tes identifiants MySQL dans `config.php`.
4. Vérifie que https://citizenrp.fr/citizen-comptes/comptes.sqlite affiche **403 Forbidden** (dossier bien protégé).

Liaison du compte Minecraft : le launcher demande un code au site, rejoint une session Mojang avec ce code, puis le site demande à Mojang qui l'a rejointe. Le site ne voit jamais le jeton Minecraft du joueur, et personne ne peut relier un compte Minecraft qui n'est pas le sien.

Pour un mod du serveur (whitelist par ex.) :
`https://citizenrp.fr/api/launcher/?action=check&key=TA_CLE&uuid=UUID_SANS_TIRETS` → `{"ok":true,"linked":true,"pseudo":"..."}`

## Réglages

Tout est dans `src/config.rs` : adresse du serveur, versions, dépôts GitHub, URL du site, RAM par défaut, `REQUIRE_CITIZEN_ACCOUNT` (mettre `false` pour autoriser à jouer sans compte Citizen).

Fichiers chez le joueur : `%APPDATA%\.citizen\` (Java, jeu, `compte.json`, `reglages.json`, `dernier-lancement.log` en cas de crash).

## Chroniques du royaume (actualités du launcher)

Le launcher affiche les 3 premières entrées de `citizen-comptes/actualites.json` sur ton site :

```json
[ { "titre": "Ouverture de la Saison 2", "date": "29/11", "texte": "Recensement au château pour recevoir ton kit." } ]
```

Modifie ce fichier par FTP : les joueurs voient les nouvelles au prochain lancement. L'état du serveur (ouvert/fermé, joueurs en ligne) est lu directement sur `mc312.boxtoplay.com:26861` toutes les 30 secondes.

Polices : Cinzel et EB Garamond (licence SIL OFL, fichiers dans `assets/fonts`). Illustration de fond générée par `outils/fond.py`.
