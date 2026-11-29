# Installateur Citizen

Un seul fichier pour les joueurs : **CitizenInstaller.exe**
→ https://github.com/yann62155-collab/citizenlauncher/releases/latest/download/CitizenInstaller.exe

Aucun compte à créer : l'installateur cherche tous les launchers Minecraft du PC, propose celui que le joueur utilise le plus récemment, et installe Citizen dessus (Minecraft 1.21.1, NeoForge 21.1.215, Citizen Updater, serveur `mc312.boxtoplay.com:26861` dans la liste multijoueur). Citizen Updater télécharge ensuite tous les mods du serveur au premier lancement.

## Launchers reconnus

| Launcher | Installation |
|---|---|
| Launcher officiel (classique ou application Xbox) | Automatique : NeoForge + profil « Citizen » avec son propre dossier de mods (`%APPDATA%\.citizen\officiel`). Le launcher doit être fermé. |
| Prism Launcher, PolyMC, PollyMC | Automatique : instance « Citizen » qui rejoint le serveur au lancement. Bouton « Jouer à Citizen » à la fin. |
| MultiMC, UltimMC, Prism portable | Automatique (cherchés sur le Bureau, Téléchargements, Documents, C:\, D:\…). |
| CurseForge, GDLauncher, ATLauncher | `Citizen.zip` créé sur le Bureau, à importer en 1 clic. |
| Modrinth App | `Citizen.mrpack` créé et ouvert directement dans Modrinth App. |
| AZ Launcher, Lunar, Badlion, Feather | Détectés mais signalés incompatibles (ils ne chargent pas NeoForge). |
| Autre | Option « fichier modpack » toujours disponible. |

Si Citizen est déjà installé sur un launcher, le bouton devient « Réparer / mettre à jour ».

## Compilation

Chaque envoi sur `main` lance GitHub Actions (gratuit sur un dépôt public) : tests, test d'installation complète sous Windows, puis Release avec `CitizenInstaller.exe`.

## Réglages

`src/config.rs` : adresse du serveur, versions, dépôt de Citizen Updater, RAM des profils (6 Go par défaut).

Polices : Cinzel et EB Garamond (licence SIL OFL, `assets/fonts`). Illustration générée par `outils/fond.py`.
