package fr.citizen.modsadmin;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;

import java.io.IOException;
import java.io.InputStream;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.MessageDigest;
import java.time.Instant;
import java.util.*;
import java.util.stream.Stream;

/**
 * Fichiers publiés pour chaque serveur, dans citizen-launcher/<id>/<dossier>/.
 * Chaque serveur a son propre dossier : rien n'est jamais mélangé.
 */
public final class Store {
    /** Dossiers que l'admin peut remplir. */
    public static final List<String> DIRS = List.of("mods", "resourcepacks", "shaderpacks", "config");
    /** Dossiers « gérés » côté joueur : ce qui y est retiré ici est retiré chez les joueurs. */
    private static final List<String> MANAGED = List.of("mods", "resourcepacks", "shaderpacks");
    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create();

    private final Path root;
    private final Settings settings;
    private final Map<String, String[]> hashCache = new HashMap<>(); // chemin -> {taille|date, sha}

    public Store(Path root, Settings settings) throws IOException {
        this.root = root;
        this.settings = settings;
        for (String id : settings.servers.keySet()) {
            for (String d : DIRS) Files.createDirectories(root.resolve(id).resolve(d));
        }
    }

    /** Dossier config/ du serveur Minecraft (null dans les tests sans serveur). */
    private Path serverConfig;

    public void setServerConfig(Path dir) {
        this.serverConfig = dir;
    }

    /** Fichiers de config/ du serveur partagés avec les joueurs : chemin relatif à config/ -> fichier. */
    private List<Map.Entry<String, Path>> sharedFiles(String id) {
        List<Map.Entry<String, Path>> out = new ArrayList<>();
        if (serverConfig == null || !id.equals(settings.localServer)) return out;
        Path base = serverConfig.toAbsolutePath().normalize();
        for (String sub : settings.sharedConfig) {
            Path dir = base.resolve(sub).normalize();
            if (!dir.startsWith(base) || !Files.isDirectory(dir)) continue;
            try (Stream<Path> w = Files.walk(dir, 6)) {
                w.filter(Files::isRegularFile).sorted().forEach(f -> {
                    try {
                        if (Files.size(f) > 50L * 1024 * 1024) return;
                    } catch (IOException e) {
                        return;
                    }
                    String rel = base.relativize(f).toString().replace('\\', '/');
                    if (rel.matches("[A-Za-z0-9 _.+()\\[\\]'&,!@#%=~-]+(/[A-Za-z0-9 _.+()\\[\\]'&,!@#%=~-]+)*")) {
                        out.add(Map.entry(rel, f));
                    }
                });
            } catch (IOException ignored) { }
        }
        return out;
    }

    /** Fichier partagé du serveur, seulement s'il fait partie des dossiers partagés. */
    public Path resolveShared(String id, String rel) {
        String n = rel.replace('\\', '/');
        for (Map.Entry<String, Path> e : sharedFiles(id)) {
            if (e.getKey().equals(n)) return e.getValue();
        }
        return null;
    }

    public boolean hasServer(String id) {
        return settings.servers.containsKey(id);
    }

    /** Chemin relatif sûr : dossier autorisé + nom sans « .. » ni chemin absolu. */
    public Path resolve(String id, String dir, String name) {
        if (!hasServer(id) || !DIRS.contains(dir) || name == null || name.isBlank()) return null;
        String n = name.replace('\\', '/');
        if (n.startsWith("/") || n.contains("..") || n.contains(":") || n.length() > 200) return null;
        if (!dir.equals("config") && n.contains("/")) return null; // sous-dossiers seulement pour config
        if (!n.matches("[A-Za-z0-9 _.+()\\[\\]'&,!@#%=~-]+(/[A-Za-z0-9 _.+()\\[\\]'&,!@#%=~-]+)*")) return null;
        Path base = root.resolve(id).resolve(dir).normalize();
        Path p = base.resolve(n).normalize();
        return p.startsWith(base) ? p : null;
    }

    // ---------- Métadonnées (versions) ----------

    private Path metaFile(String id) {
        return root.resolve(id).resolve("meta.json");
    }

    public synchronized JsonObject meta(String id) {
        try {
            if (Files.exists(metaFile(id))) {
                return GSON.fromJson(Files.readString(metaFile(id)), JsonObject.class);
            }
        } catch (Exception ignored) { }
        JsonObject m = new JsonObject();
        m.addProperty("revision", 0);
        m.addProperty("minecraft", "1.21.1");
        m.addProperty("neoforge", "21.1.215");
        m.addProperty("force", false);
        m.addProperty("updated", Instant.now().toString());
        return m;
    }

    private void saveMeta(String id, JsonObject m) throws IOException {
        m.addProperty("updated", Instant.now().toString());
        Files.writeString(metaFile(id), GSON.toJson(m));
    }

    /** Chaque changement crée une nouvelle version : les launchers se mettent à jour. */
    public synchronized void bump(String id, String what) throws IOException {
        JsonObject m = meta(id);
        m.addProperty("revision", m.get("revision").getAsInt() + 1);
        saveMeta(id, m);
        log(id, what);
    }

    public synchronized void setVersions(String id, String minecraft, String neoforge, boolean force) throws IOException {
        JsonObject m = meta(id);
        m.addProperty("minecraft", minecraft);
        m.addProperty("neoforge", neoforge);
        m.addProperty("force", force);
        m.addProperty("revision", m.get("revision").getAsInt() + 1);
        saveMeta(id, m);
        log(id, "versions : Minecraft " + minecraft + ", NeoForge " + neoforge + (force ? " (mise à jour forcée)" : ""));
    }

    // ---------- Fichiers ----------

    public synchronized void save(String id, String dir, String name, InputStream body, long length) throws IOException {
        Path dest = resolve(id, dir, name);
        if (dest == null) throw new IOException("nom ou dossier refusé");
        Files.createDirectories(dest.getParent());
        Path tmp = dest.resolveSibling(dest.getFileName() + ".envoi");
        try (var out = Files.newOutputStream(tmp)) {
            byte[] buf = new byte[65536];
            long left = length;
            while (left > 0) {
                int n = body.read(buf, 0, (int) Math.min(buf.length, left));
                if (n < 0) throw new IOException("envoi interrompu");
                out.write(buf, 0, n);
                left -= n;
            }
        }
        Files.move(tmp, dest, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        setRemoved(id, dir + "/" + name.replace('\\', '/'), false);
        bump(id, "ajouté : " + dir + "/" + name + " (" + length + " octets)");
    }

    /** Retire un fichier (déplacé dans la corbeille du serveur, jamais effacé directement). */
    public synchronized void remove(String id, String dir, String name) throws IOException {
        Path p = resolve(id, dir, name);
        if (p == null || !Files.isRegularFile(p)) throw new IOException("fichier introuvable");
        Path trash = root.resolve(id).resolve(".corbeille").resolve(Instant.now().toString().replace(':', '-')).resolve(dir).resolve(name);
        Files.createDirectories(trash.getParent());
        Files.move(p, trash, StandardCopyOption.REPLACE_EXISTING);
        if (MANAGED.contains(dir)) setRemoved(id, dir + "/" + name.replace('\\', '/'), true);
        bump(id, "retiré : " + dir + "/" + name);
    }

    /** Fichiers retirés depuis le panneau : les launchers les enlèvent chez les joueurs. */
    public synchronized List<String> removed(String id) {
        List<String> out = new ArrayList<>();
        JsonObject m = meta(id);
        if (m.has("retires")) m.getAsJsonArray("retires").forEach(e -> out.add(e.getAsString()));
        return out;
    }

    private void setRemoved(String id, String path, boolean on) throws IOException {
        List<String> list = removed(id);
        list.remove(path);
        if (on) list.add(path);
        while (list.size() > 1000) list.remove(0);
        JsonObject m = meta(id);
        JsonArray a = new JsonArray();
        list.forEach(a::add);
        m.add("retires", a);
        saveMeta(id, m);
    }

    public record Entry(String dir, String name, long size, String sha256, long modified) {}

    public synchronized List<Entry> list(String id) throws IOException {
        List<Entry> out = new ArrayList<>();
        for (String d : DIRS) {
            Path base = root.resolve(id).resolve(d);
            if (!Files.isDirectory(base)) continue;
            try (Stream<Path> s = Files.walk(base)) {
                for (Path p : (Iterable<Path>) s.sorted()::iterator) {
                    if (!Files.isRegularFile(p) || p.getFileName().toString().endsWith(".envoi")) continue;
                    String rel = base.relativize(p).toString().replace('\\', '/');
                    long size = Files.size(p);
                    long mod = Files.getLastModifiedTime(p).toMillis();
                    out.add(new Entry(d, rel, size, sha256(p, size, mod), mod));
                }
            }
        }
        return out;
    }

    private String sha256(Path p, long size, long mod) throws IOException {
        String key = size + "|" + mod;
        String[] c = hashCache.get(p.toString());
        if (c != null && c[0].equals(key)) return c[1];
        try (InputStream in = Files.newInputStream(p)) {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] buf = new byte[65536];
            int n;
            while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
            String sha = HexFormat.of().formatHex(md.digest());
            hashCache.put(p.toString(), new String[]{key, sha});
            return sha;
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IOException(e);
        }
    }

    /** Manifeste lu par le Citizen Launcher (même format que ceux du dépôt GitHub). */
    public synchronized String manifest(String id) throws IOException {
        JsonObject meta = meta(id);
        JsonObject m = new JsonObject();
        m.addProperty("id", id);
        m.addProperty("version", "1." + meta.get("revision").getAsInt());
        m.addProperty("minecraft", meta.get("minecraft").getAsString());
        m.addProperty("neoforge", meta.get("neoforge").getAsString());
        m.addProperty("force", meta.has("force") && meta.get("force").getAsBoolean());
        JsonArray managed = new JsonArray();
        MANAGED.forEach(managed::add);
        m.add("managed_dirs", managed);
        JsonArray files = new JsonArray();
        for (Entry e : list(id)) {
            JsonObject f = new JsonObject();
            f.addProperty("path", e.dir() + "/" + e.name());
            f.addProperty("url", settings.publicUrl + "/files/" + id + "/" + e.dir() + "/" + encodePath(e.name()));
            f.addProperty("size", e.size());
            f.addProperty("sha256", e.sha256());
            f.addProperty("optional", false);
            files.add(f);
        }
        // Fichiers de config du serveur (skins des PNJ…), sauf si le panneau a déjà le même chemin.
        Set<String> taken = new HashSet<>();
        for (Entry e : list(id)) taken.add(e.dir() + "/" + e.name());
        MessageDigest all;
        try {
            all = MessageDigest.getInstance("SHA-256");
        } catch (java.security.NoSuchAlgorithmException ex) {
            throw new IOException(ex);
        }
        int shared = 0;
        for (Map.Entry<String, Path> e : sharedFiles(id)) {
            String path = "config/" + e.getKey();
            if (taken.contains(path)) continue;
            Path f = e.getValue();
            long size = Files.size(f);
            String sha = sha256(f, size, Files.getLastModifiedTime(f).toMillis());
            JsonObject o = new JsonObject();
            o.addProperty("path", path);
            o.addProperty("url", settings.publicUrl + "/files/" + id + "/_serveur/" + encodePath(e.getKey()));
            o.addProperty("size", size);
            o.addProperty("sha256", sha);
            o.addProperty("optional", false);
            files.add(o);
            all.update((path + sha).getBytes(StandardCharsets.UTF_8));
            shared++;
        }
        if (shared > 0) {
            m.addProperty("version", m.get("version").getAsString() + "+s" + HexFormat.of().formatHex(all.digest()).substring(0, 8));
        }
        m.add("files", files);
        JsonArray gone = new JsonArray();
        removed(id).stream().filter(x -> !taken.contains(x)).forEach(gone::add);
        m.add("removed", gone);
        return GSON.toJson(m);
    }

    private static String encodePath(String rel) {
        StringBuilder sb = new StringBuilder();
        for (String part : rel.split("/")) {
            if (sb.length() > 0) sb.append('/');
            sb.append(URLEncoder.encode(part, StandardCharsets.UTF_8).replace("+", "%20"));
        }
        return sb.toString();
    }

    // ---------- Actualités du launcher ----------

    private Path newsFile() {
        return root.resolve("_actualites.json");
    }

    public synchronized JsonObject news() {
        try {
            if (Files.exists(newsFile())) return GSON.fromJson(Files.readString(newsFile()), JsonObject.class);
        } catch (Exception ignored) { }
        JsonObject o = new JsonObject();
        o.addProperty("annonce", "");
        o.addProperty("annonce_type", "info");
        o.add("news", new JsonArray());
        return o;
    }

    private void saveNews(JsonObject o) throws IOException {
        o.addProperty("updated", Instant.now().toString());
        Files.createDirectories(root);
        Path tmp = root.resolve("_actualites.json.tmp");
        Files.writeString(tmp, GSON.toJson(o));
        Files.move(tmp, newsFile(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
    }

    /** Ajoute une actualité en tête de liste. server = id d'un serveur ou « all ». */
    public synchronized void addNews(String server, String type, String title, String text) throws IOException {
        if (!server.equals("all") && !hasServer(server)) throw new IOException("serveur inconnu : " + server);
        JsonObject o = news();
        JsonArray old = o.getAsJsonArray("news");
        JsonArray list = new JsonArray();
        JsonObject n = new JsonObject();
        n.addProperty("id", Long.toString(System.currentTimeMillis(), 36));
        n.addProperty("server", server);
        n.addProperty("type", type);
        n.addProperty("title", title);
        n.addProperty("text", text);
        n.addProperty("date", java.time.LocalDate.now().toString());
        list.add(n);
        for (int i = 0; i < old.size() && i < 49; i++) list.add(old.get(i));
        o.add("news", list);
        saveNews(o);
    }

    public synchronized void deleteNews(String id) throws IOException {
        JsonObject o = news();
        JsonArray list = new JsonArray();
        boolean found = false;
        for (var e : o.getAsJsonArray("news")) {
            if (e.getAsJsonObject().get("id").getAsString().equals(id)) found = true;
            else list.add(e);
        }
        if (!found) throw new IOException("actualité introuvable");
        o.add("news", list);
        saveNews(o);
    }

    /** Annonce en bandeau en haut du launcher (vide = pas de bandeau). */
    public synchronized void setAnnonce(String text, String type) throws IOException {
        JsonObject o = news();
        o.addProperty("annonce", text);
        o.addProperty("annonce_type", type);
        saveNews(o);
    }

    public synchronized String newsPublic() {
        return GSON.toJson(news());
    }

    // ---------- Mise à jour du launcher ----------

    private Path launcherDir() {
        return root.resolve("_launcher");
    }

    public Path launcherExe() {
        return launcherDir().resolve("CitizenLauncher.exe");
    }

    public synchronized JsonObject launcherMeta() {
        try {
            Path f = launcherDir().resolve("launcher.json");
            if (Files.exists(f)) return GSON.fromJson(Files.readString(f), JsonObject.class);
        } catch (Exception ignored) { }
        JsonObject m = new JsonObject();
        m.addProperty("version", "");
        m.addProperty("notes", "");
        m.addProperty("mandatory", false);
        return m;
    }

    private void saveLauncherMeta(JsonObject m) throws IOException {
        Files.createDirectories(launcherDir());
        m.addProperty("updated", Instant.now().toString());
        Files.writeString(launcherDir().resolve("launcher.json"), GSON.toJson(m));
    }

    /** Publie un nouveau CitizenLauncher.exe (vérifie que c'est bien un programme Windows). */
    public synchronized void saveLauncher(InputStream body, long length, String version, String notes, boolean mandatory) throws IOException {
        Files.createDirectories(launcherDir());
        Path tmp = launcherDir().resolve("CitizenLauncher.exe.envoi");
        try (var out = Files.newOutputStream(tmp)) {
            byte[] buf = new byte[65536];
            long left = length;
            while (left > 0) {
                int n = body.read(buf, 0, (int) Math.min(buf.length, left));
                if (n < 0) throw new IOException("envoi interrompu");
                out.write(buf, 0, n);
                left -= n;
            }
        }
        publishLauncher(tmp, version, notes, mandatory);
    }

    private void publishLauncher(Path tmp, String version, String notes, boolean mandatory) throws IOException {
        byte[] head = new byte[2];
        try (InputStream in = Files.newInputStream(tmp)) {
            if (in.read(head) != 2 || head[0] != 'M' || head[1] != 'Z') {
                Files.deleteIfExists(tmp);
                throw new IOException("ce fichier n'est pas un programme Windows (.exe)");
            }
        }
        Path exe = launcherExe();
        if (Files.exists(exe)) {
            String old = launcherMeta().get("version").getAsString();
            Files.copy(exe, launcherDir().resolve("CitizenLauncher-" + (old.isEmpty() ? "ancien" : old) + ".exe"), StandardCopyOption.REPLACE_EXISTING);
        }
        Files.move(tmp, exe, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        long size = Files.size(exe);
        JsonObject m = new JsonObject();
        m.addProperty("version", version);
        m.addProperty("notes", notes);
        m.addProperty("mandatory", mandatory);
        m.addProperty("size", size);
        m.addProperty("sha256", sha256(exe, size, Files.getLastModifiedTime(exe).toMillis()));
        saveLauncherMeta(m);
        logLauncher("launcher " + version + " publié" + (mandatory ? " (obligatoire)" : ""));
    }

    public synchronized void setLauncherInfo(String notes, boolean mandatory) throws IOException {
        JsonObject m = launcherMeta();
        m.addProperty("notes", notes);
        m.addProperty("mandatory", mandatory);
        saveLauncherMeta(m);
        logLauncher("infos du launcher modifiées" + (mandatory ? " (obligatoire)" : ""));
    }

    /** Télécharge la dernière Release GitHub du launcher et la publie. Renvoie la version. */
    public String importLauncherFromGitHub(String repo, String notes, boolean mandatory) throws IOException {
        java.net.http.HttpClient c = java.net.http.HttpClient.newBuilder().followRedirects(java.net.http.HttpClient.Redirect.ALWAYS)
                .connectTimeout(java.time.Duration.ofSeconds(20)).build();
        try {
            var rel = c.send(java.net.http.HttpRequest.newBuilder(java.net.URI.create("https://api.github.com/repos/" + repo + "/releases/latest"))
                    .header("User-Agent", "CitizenModsAdmin").build(), java.net.http.HttpResponse.BodyHandlers.ofString());
            if (rel.statusCode() != 200) throw new IOException("GitHub a répondu " + rel.statusCode());
            JsonObject j = GSON.fromJson(rel.body(), JsonObject.class);
            String version = j.get("tag_name").getAsString().replaceFirst("^v", "");
            String url = null;
            for (var a : j.getAsJsonArray("assets")) {
                if (a.getAsJsonObject().get("name").getAsString().equals("CitizenLauncher.exe")) {
                    url = a.getAsJsonObject().get("browser_download_url").getAsString();
                }
            }
            if (url == null) throw new IOException("CitizenLauncher.exe absent de la Release " + version);
            Files.createDirectories(launcherDir());
            Path tmp = launcherDir().resolve("CitizenLauncher.exe.envoi");
            var dl = c.send(java.net.http.HttpRequest.newBuilder(java.net.URI.create(url)).header("User-Agent", "CitizenModsAdmin").build(),
                    java.net.http.HttpResponse.BodyHandlers.ofFile(tmp));
            if (dl.statusCode() != 200) throw new IOException("téléchargement refusé (" + dl.statusCode() + ")");
            synchronized (this) {
                publishLauncher(tmp, version, notes.isBlank() ? (j.has("name") ? j.get("name").getAsString() : "") : notes, mandatory);
            }
            return version;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException("interrompu");
        }
    }

    /** Informations publiques lues par le launcher au démarrage. */
    public synchronized String launcherLatest() {
        JsonObject m = launcherMeta();
        JsonObject o = new JsonObject();
        o.addProperty("version", m.get("version").getAsString());
        o.addProperty("notes", m.has("notes") ? m.get("notes").getAsString() : "");
        o.addProperty("mandatory", m.has("mandatory") && m.get("mandatory").getAsBoolean());
        o.addProperty("size", m.has("size") ? m.get("size").getAsLong() : 0);
        o.addProperty("sha256", m.has("sha256") ? m.get("sha256").getAsString() : "");
        o.addProperty("url", Files.exists(launcherExe()) ? settings.publicUrl + "/launcher/CitizenLauncher.exe" : "");
        return GSON.toJson(o);
    }

    private void logLauncher(String line) throws IOException {
        Files.createDirectories(launcherDir());
        Files.writeString(launcherDir().resolve("journal.log"), "[" + Instant.now() + "] " + line + "\n", StandardCharsets.UTF_8,
                StandardOpenOption.CREATE, StandardOpenOption.APPEND);
    }

    public synchronized String launcherJournal() {
        try {
            List<String> lines = Files.readAllLines(launcherDir().resolve("journal.log"), StandardCharsets.UTF_8);
            return String.join("\n", lines.subList(Math.max(0, lines.size() - 100), lines.size()));
        } catch (IOException e) {
            return "";
        }
    }

    // ---------- Journal ----------

    private void log(String id, String line) throws IOException {
        Path f = root.resolve(id).resolve("journal.log");
        Files.writeString(f, "[" + Instant.now() + "] " + line + "\n", StandardCharsets.UTF_8,
                StandardOpenOption.CREATE, StandardOpenOption.APPEND);
    }

    public synchronized String journal(String id) {
        try {
            List<String> lines = Files.readAllLines(root.resolve(id).resolve("journal.log"), StandardCharsets.UTF_8);
            return String.join("\n", lines.subList(Math.max(0, lines.size() - 200), lines.size()));
        } catch (IOException e) {
            return "";
        }
    }
}
