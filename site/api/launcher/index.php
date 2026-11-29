<?php
// API du Launcher Citizen : https://citizenrp.fr/api/launcher/?action=...
declare(strict_types=1);
require __DIR__ . '/../../citizen-comptes/db.php';

header('Content-Type: application/json; charset=utf-8');
header('Cache-Control: no-store');

function reply(array $data, int $code = 200): void {
    http_response_code($code);
    echo json_encode($data, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
    exit;
}
function fail(string $msg, int $code = 400): void {
    reply(['ok' => false, 'error' => $msg], $code);
}

/** Utilisateur lié au jeton envoyé par le launcher. */
function user_from_token(string $token): array {
    if ($token === '') fail('non connecté', 401);
    $db = citizen_db();
    $s = $db->prepare('SELECT u.* FROM tokens t JOIN users u ON u.id = t.user_id WHERE t.token_hash = ?');
    $s->execute([hash('sha256', $token)]);
    $u = $s->fetch();
    if (!$u) fail('session Citizen expirée', 401);
    $db->prepare('UPDATE tokens SET last_used = ? WHERE token_hash = ?')->execute([time(), hash('sha256', $token)]);
    return $u;
}

function mojang_has_joined(string $name, string $serverId): ?array {
    $url = 'https://sessionserver.mojang.com/session/minecraft/hasJoined?username='
        . rawurlencode($name) . '&serverId=' . rawurlencode($serverId);
    if (function_exists('curl_init')) {
        $c = curl_init($url);
        curl_setopt_array($c, [CURLOPT_RETURNTRANSFER => true, CURLOPT_TIMEOUT => 10]);
        $body = curl_exec($c);
        $code = (int)curl_getinfo($c, CURLINFO_HTTP_CODE);
        curl_close($c);
    } else {
        $body = @file_get_contents($url, false, stream_context_create(['http' => ['timeout' => 10]]));
        $code = $body === false || $body === '' ? 204 : 200;
    }
    if ($code !== 200 || !$body) return null;
    $j = json_decode($body, true);
    return is_array($j) && isset($j['id'], $j['name']) ? $j : null;
}

$action = $_GET['action'] ?? '';
$in = json_decode(file_get_contents('php://input') ?: '{}', true) ?: [];

try {
    $db = citizen_db();
    switch ($action) {
        case 'login': {
            if (citizen_rate_limited()) fail('trop d\'essais, réessaie dans 15 minutes', 429);
            $login = trim((string)($in['login'] ?? ''));
            $pass = (string)($in['password'] ?? '');
            $s = $db->prepare('SELECT * FROM users WHERE LOWER(pseudo) = LOWER(?) OR LOWER(email) = LOWER(?)');
            $s->execute([$login, $login]);
            $u = $s->fetch();
            if (!$u || !password_verify($pass, $u['pass_hash'])) {
                citizen_count_attempt();
                fail('pseudo/e-mail ou mot de passe incorrect', 401);
            }
            $token = bin2hex(random_bytes(32));
            $db->prepare('INSERT INTO tokens (token_hash, user_id, created_at, last_used) VALUES (?, ?, ?, ?)')
                ->execute([hash('sha256', $token), $u['id'], time(), time()]);
            reply(['ok' => true, 'token' => $token, 'pseudo' => $u['pseudo']]);
        }
        case 'me': {
            $u = user_from_token((string)($in['token'] ?? ''));
            reply(['ok' => true, 'pseudo' => $u['pseudo'], 'mc_name' => $u['mc_name'], 'mc_uuid' => $u['mc_uuid']]);
        }
        case 'link_start': {
            $u = user_from_token((string)($in['token'] ?? ''));
            $db->prepare('DELETE FROM link_nonces WHERE created_at < ?')->execute([time() - 300]);
            $sid = bin2hex(random_bytes(16));
            $db->prepare('INSERT INTO link_nonces (server_id, user_id, created_at) VALUES (?, ?, ?)')
                ->execute([$sid, $u['id'], time()]);
            reply(['ok' => true, 'server_id' => $sid]);
        }
        case 'link_finish': {
            $u = user_from_token((string)($in['token'] ?? ''));
            $sid = (string)($in['server_id'] ?? '');
            $name = (string)($in['mc_name'] ?? '');
            $s = $db->prepare('SELECT * FROM link_nonces WHERE server_id = ? AND user_id = ? AND created_at >= ?');
            $s->execute([$sid, $u['id'], time() - 300]);
            if (!$s->fetch()) fail('vérification expirée, réessaie');
            $db->prepare('DELETE FROM link_nonces WHERE server_id = ?')->execute([$sid]);
            // Mojang confirme que ce joueur possède bien ce compte Minecraft.
            $p = mojang_has_joined($name, $sid);
            if (!$p) fail('Mojang n\'a pas confirmé ton compte Minecraft', 403);
            $uuid = strtolower($p['id']);
            $s = $db->prepare('SELECT pseudo FROM users WHERE mc_uuid = ? AND id <> ?');
            $s->execute([$uuid, $u['id']]);
            if ($other = $s->fetchColumn()) {
                fail('ce compte Minecraft est déjà relié au compte Citizen « ' . $other . ' »', 409);
            }
            $db->prepare('UPDATE users SET mc_uuid = ?, mc_name = ?, linked_at = ? WHERE id = ?')
                ->execute([$uuid, $p['name'], time(), $u['id']]);
            reply(['ok' => true, 'mc_name' => $p['name']]);
        }
        case 'check': {
            // Pour les mods du serveur : ?action=check&key=CLE&uuid=... (ou &name=...)
            $key = (string)($_GET['key'] ?? $in['key'] ?? '');
            if (!hash_equals(citizen_config()['server_key'], $key)) fail('clé invalide', 403);
            $uuid = strtolower(str_replace('-', '', (string)($_GET['uuid'] ?? $in['uuid'] ?? '')));
            $name = (string)($_GET['name'] ?? $in['name'] ?? '');
            $s = $uuid !== ''
                ? $db->prepare('SELECT pseudo, mc_name, mc_uuid FROM users WHERE mc_uuid = ?')
                : $db->prepare('SELECT pseudo, mc_name, mc_uuid FROM users WHERE LOWER(mc_name) = LOWER(?)');
            $s->execute([$uuid !== '' ? $uuid : $name]);
            $u = $s->fetch();
            reply(['ok' => true, 'linked' => (bool)$u, 'pseudo' => $u['pseudo'] ?? null, 'mc_name' => $u['mc_name'] ?? null]);
        }
        case 'news': {
            // Chroniques affichées dans le launcher : modifie citizen-comptes/actualites.json
            $f = __DIR__ . '/../../citizen-comptes/actualites.json';
            $list = is_file($f) ? (json_decode((string)file_get_contents($f), true) ?: []) : [];
            reply(['ok' => true, 'news' => array_slice($list, 0, 4)]);
        }
        case 'logout': {
            $db->prepare('DELETE FROM tokens WHERE token_hash = ?')->execute([hash('sha256', (string)($in['token'] ?? ''))]);
            reply(['ok' => true]);
        }
        default:
            fail('action inconnue', 404);
    }
} catch (Throwable $e) {
    error_log('[citizen-api] ' . $e->getMessage());
    fail('erreur du serveur Citizen, réessaie plus tard', 500);
}
