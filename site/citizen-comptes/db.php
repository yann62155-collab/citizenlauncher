<?php
// Accès à la base des comptes Citizen (SQLite ou MySQL).
function citizen_config(): array {
    static $c = null;
    if ($c === null) $c = require __DIR__ . '/config.php';
    return $c;
}

function citizen_db(): PDO {
    static $pdo = null;
    if ($pdo) return $pdo;
    $c = citizen_config();
    $pdo = new PDO($c['dsn'], $c['user'], $c['pass'], [
        PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION,
        PDO::ATTR_DEFAULT_FETCH_MODE => PDO::FETCH_ASSOC,
    ]);
    $mysql = str_starts_with($c['dsn'], 'mysql:');
    $id = $mysql ? 'INT AUTO_INCREMENT PRIMARY KEY' : 'INTEGER PRIMARY KEY AUTOINCREMENT';
    $txt = $mysql ? 'VARCHAR(190)' : 'TEXT';
    $pdo->exec("CREATE TABLE IF NOT EXISTS users (
        id $id,
        pseudo $txt NOT NULL UNIQUE,
        email $txt NOT NULL UNIQUE,
        pass_hash VARCHAR(255) NOT NULL,
        created_at INTEGER NOT NULL,
        mc_uuid $txt NULL UNIQUE,
        mc_name $txt NULL,
        linked_at INTEGER NULL
    )");
    $pdo->exec("CREATE TABLE IF NOT EXISTS tokens (
        token_hash CHAR(64) PRIMARY KEY,
        user_id INTEGER NOT NULL,
        created_at INTEGER NOT NULL,
        last_used INTEGER NOT NULL
    )");
    $pdo->exec("CREATE TABLE IF NOT EXISTS link_nonces (
        server_id $txt PRIMARY KEY,
        user_id INTEGER NOT NULL,
        created_at INTEGER NOT NULL
    )");
    $pdo->exec("CREATE TABLE IF NOT EXISTS attempts (
        ip $txt NOT NULL,
        at INTEGER NOT NULL
    )");
    return $pdo;
}

function citizen_ip(): string {
    return $_SERVER['REMOTE_ADDR'] ?? '0.0.0.0';
}

/** Limite : $max essais par $window secondes et par adresse IP. */
function citizen_rate_limited(int $max = 10, int $window = 900): bool {
    $db = citizen_db();
    $db->prepare('DELETE FROM attempts WHERE at < ?')->execute([time() - $window]);
    $s = $db->prepare('SELECT COUNT(*) FROM attempts WHERE ip = ?');
    $s->execute([citizen_ip()]);
    return (int)$s->fetchColumn() >= $max;
}

function citizen_count_attempt(): void {
    citizen_db()->prepare('INSERT INTO attempts (ip, at) VALUES (?, ?)')->execute([citizen_ip(), time()]);
}
