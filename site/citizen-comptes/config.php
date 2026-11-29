<?php
// Réglages des comptes Citizen. Ce dossier est protégé (.htaccess).
return [
    // Base de données. Par défaut : fichier SQLite dans ce dossier (rien à configurer).
    // Pour MySQL (BoxToPlay) : 'dsn' => 'mysql:host=localhost;dbname=NOM;charset=utf8mb4', 'user' => '...', 'pass' => '...'
    'dsn'  => 'sqlite:' . __DIR__ . '/comptes.sqlite',
    'user' => null,
    'pass' => null,

    // Clé secrète pour que les mods du serveur demandent « ce joueur a-t-il un compte Citizen ? ».
    // CHANGE-LA (longue suite de lettres et chiffres).
    'server_key' => 'change-moi-cle-serveur-citizen',

    // Lien de téléchargement de l'installateur affiché après l'inscription.
    'installer_url' => 'https://github.com/yann62155-collab/citizenlauncher/releases/latest/download/CitizenInstaller.exe',
];
