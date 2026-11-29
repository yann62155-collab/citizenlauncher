<?php
// Page d'inscription : https://citizenrp.fr/register
declare(strict_types=1);
require __DIR__ . '/../citizen-comptes/db.php';
session_start();
if (empty($_SESSION['csrf'])) $_SESSION['csrf'] = bin2hex(random_bytes(16));

$errors = [];
$done = false;
$pseudo = $email = '';

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    $pseudo = trim((string)($_POST['pseudo'] ?? ''));
    $email = trim((string)($_POST['email'] ?? ''));
    $pass = (string)($_POST['password'] ?? '');
    $pass2 = (string)($_POST['password2'] ?? '');

    if (!hash_equals($_SESSION['csrf'], (string)($_POST['csrf'] ?? ''))) $errors[] = 'Formulaire expiré, recharge la page.';
    if (!empty($_POST['site'])) $errors[] = 'Inscription refusée.'; // piège à robots
    if (!preg_match('/^[A-Za-z0-9_]{3,16}$/', $pseudo)) $errors[] = 'Le pseudo doit faire 3 à 16 caractères (lettres, chiffres, _).';
    if (!filter_var($email, FILTER_VALIDATE_EMAIL)) $errors[] = 'Adresse e-mail invalide.';
    if (strlen($pass) < 8) $errors[] = 'Le mot de passe doit faire au moins 8 caractères.';
    if ($pass !== $pass2) $errors[] = 'Les deux mots de passe ne sont pas identiques.';
    if (!isset($_POST['regles'])) $errors[] = 'Tu dois accepter le règlement du serveur.';

    if (!$errors) {
        try {
            if (citizen_rate_limited(5, 3600)) {
                $errors[] = 'Trop d\'inscriptions depuis ta connexion, réessaie plus tard.';
            } else {
                $db = citizen_db();
                $s = $db->prepare('SELECT LOWER(pseudo) = LOWER(?) AS p FROM users WHERE LOWER(pseudo) = LOWER(?) OR LOWER(email) = LOWER(?)');
                $s->execute([$pseudo, $pseudo, $email]);
                $row = $s->fetch();
                if ($row) {
                    $errors[] = $row['p'] ? 'Ce pseudo est déjà pris.' : 'Un compte existe déjà avec cette adresse e-mail.';
                } else {
                    $db->prepare('INSERT INTO users (pseudo, email, pass_hash, created_at) VALUES (?, ?, ?, ?)')
                        ->execute([$pseudo, strtolower($email), password_hash($pass, PASSWORD_DEFAULT), time()]);
                    citizen_count_attempt();
                    $done = true;
                    $_SESSION['csrf'] = bin2hex(random_bytes(16));
                }
            }
        } catch (Throwable $e) {
            error_log('[citizen-register] ' . $e->getMessage());
            $errors[] = 'Erreur du serveur, réessaie plus tard.';
        }
    }
}
$h = fn($s) => htmlspecialchars((string)$s, ENT_QUOTES, 'UTF-8');
$installer = citizen_config()['installer_url'];
?><!DOCTYPE html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Créer mon compte — Citizen</title>
<style>
  :root { --noir:#120f0c; --panneau:#1e1914; --or:#c9a227; --or2:#8c7028; --rouge:#7a1f1f; --parchemin:#e8dcbe; }
  * { box-sizing: border-box; }
  body { margin:0; min-height:100vh; background: radial-gradient(circle at top, #2a2018, var(--noir) 70%);
         color: var(--parchemin); font-family: Georgia, "Times New Roman", serif; display:flex; align-items:center; justify-content:center; padding:24px; }
  .carte { width:100%; max-width:440px; background:var(--panneau); border:1px solid var(--or2); border-radius:8px; padding:28px;
           box-shadow: 0 10px 40px rgba(0,0,0,.6); }
  h1 { margin:0 0 4px; text-align:center; color:var(--or); letter-spacing:6px; font-size:34px; }
  .sous { text-align:center; font-style:italic; margin:0 0 22px; opacity:.85; }
  label { display:block; margin:14px 0 6px; color:var(--or); font-size:15px; }
  input[type=text], input[type=email], input[type=password] { width:100%; padding:11px 12px; border-radius:5px; border:1px solid var(--or2);
         background:#0c0a08; color:var(--parchemin); font-size:16px; }
  input:focus { outline:none; border-color:var(--or); }
  .case { display:flex; gap:8px; align-items:flex-start; margin-top:16px; font-size:14px; }
  button, .bouton { display:block; width:100%; margin-top:22px; padding:14px; border-radius:5px; border:1.5px solid var(--or);
         background:var(--rouge); color:var(--parchemin); font-size:19px; font-family:inherit; font-weight:bold; letter-spacing:2px; cursor:pointer; text-align:center; text-decoration:none; }
  button:hover, .bouton:hover { background:#922727; }
  .erreurs { background:#3a1414; border:1px solid var(--rouge); border-radius:5px; padding:10px 14px; margin-bottom:10px; }
  .erreurs p { margin:4px 0; }
  .ok { text-align:center; }
  .ok ol { text-align:left; line-height:1.7; }
  .cache { position:absolute; left:-9999px; }
  .pied { text-align:center; margin-top:18px; font-size:14px; }
  a { color:var(--or); }
</style>
</head>
<body>
<main class="carte">
  <h1>CITIZEN</h1>
  <p class="sous">Créer mon compte du royaume</p>

<?php if ($done): ?>
  <div class="ok">
    <p>Bienvenue, <strong><?= $h($pseudo) ?></strong> ! Ton compte Citizen est créé.</p>
    <ol>
      <li>Télécharge et lance l'installateur Citizen.</li>
      <li>Dans le launcher, connecte ton compte Minecraft (Microsoft).</li>
      <li>Connecte-toi avec ton pseudo Citizen et ton mot de passe.</li>
      <li>Clique sur <strong>JOUER</strong> : tu arrives directement sur le serveur.</li>
    </ol>
    <a class="bouton" href="<?= $h($installer) ?>">Télécharger l'installateur</a>
  </div>
<?php else: ?>
  <?php if ($errors): ?>
    <div class="erreurs"><?php foreach ($errors as $e): ?><p>⚠ <?= $h($e) ?></p><?php endforeach; ?></div>
  <?php endif; ?>
  <form method="post" autocomplete="on">
    <input type="hidden" name="csrf" value="<?= $h($_SESSION['csrf']) ?>">
    <input class="cache" type="text" name="site" tabindex="-1" autocomplete="off">
    <label for="pseudo">Pseudo Citizen</label>
    <input id="pseudo" type="text" name="pseudo" value="<?= $h($pseudo) ?>" maxlength="16" required pattern="[A-Za-z0-9_]{3,16}">
    <label for="email">Adresse e-mail</label>
    <input id="email" type="email" name="email" value="<?= $h($email) ?>" required>
    <label for="password">Mot de passe (8 caractères minimum)</label>
    <input id="password" type="password" name="password" minlength="8" required autocomplete="new-password">
    <label for="password2">Confirme le mot de passe</label>
    <input id="password2" type="password" name="password2" minlength="8" required autocomplete="new-password">
    <label class="case"><input type="checkbox" name="regles" required> J'accepte le règlement du serveur Citizen.</label>
    <button type="submit">CRÉER MON COMPTE</button>
  </form>
  <p class="pied">Il te faut Minecraft Java Edition. Sur Xbox ou téléphone, rejoins Citizen depuis Minecraft Bedrock.</p>
<?php endif; ?>
</main>
</body>
</html>
