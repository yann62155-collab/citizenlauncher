package fr.citizen.modsadmin;

import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;

import java.io.*;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.*;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Petit serveur HTTP (sans dépendance) :
 *  - GET  /                          panneau d'administration
 *  - GET  /manifest/<id>.json        manifeste public lu par le launcher
 *  - GET  /files/<id>/<dossier>/<nom> téléchargement public (reprise avec Range)
 *  - API protégée par mot de passe : /api/login, /api/state, /api/upload, /api/delete, /api/versions, /api/journal
 */
public final class PanelServer {
    private static final Gson GSON = new Gson();
    private static final long MAX_UPLOAD = 1024L * 1024 * 1024; // 1 Go

    private final Settings settings;
    private final Store store;
    private final Map<String, Long> sessions = new ConcurrentHashMap<>();
    private final Map<String, int[]> failures = new ConcurrentHashMap<>();
    private ServerSocket socket;
    private ExecutorService pool;
    private volatile boolean running;

    public PanelServer(Settings settings, Store store) {
        this.settings = settings;
        this.store = store;
    }

    public void start() throws IOException {
        socket = new ServerSocket();
        socket.setReuseAddress(true);
        socket.bind(new InetSocketAddress(settings.port));
        pool = Executors.newFixedThreadPool(8, r -> {
            Thread t = new Thread(r, "CitizenModsAdmin-HTTP");
            t.setDaemon(true);
            return t;
        });
        running = true;
        Thread accept = new Thread(() -> {
            while (running) {
                try {
                    Socket s = socket.accept();
                    pool.submit(() -> handle(s));
                } catch (IOException e) {
                    if (running) Log.LOG.warn("Connexion refusée", e);
                }
            }
        }, "CitizenModsAdmin-Accept");
        accept.setDaemon(true);
        accept.start();
    }

    public void stop() {
        running = false;
        try { socket.close(); } catch (IOException ignored) { }
        pool.shutdownNow();
    }

    // ---------- Requêtes ----------

    private record Request(String method, String path, Map<String, String> query, Map<String, String> headers, InputStream body, String ip) {
        String header(String k) { return headers.getOrDefault(k.toLowerCase(Locale.ROOT), ""); }
        long length() { try { return Long.parseLong(header("content-length").trim()); } catch (Exception e) { return 0; } }
    }

    private void handle(Socket s) {
        try (s) {
            s.setSoTimeout(60_000);
            InputStream in = new BufferedInputStream(s.getInputStream());
            OutputStream out = new BufferedOutputStream(s.getOutputStream());
            String line = readLine(in);
            if (line == null || line.isEmpty()) return;
            String[] parts = line.split(" ");
            if (parts.length < 2) return;
            Map<String, String> headers = new HashMap<>();
            String h;
            while ((h = readLine(in)) != null && !h.isEmpty()) {
                int i = h.indexOf(':');
                if (i > 0) headers.put(h.substring(0, i).trim().toLowerCase(Locale.ROOT), h.substring(i + 1).trim());
            }
            String target = parts[1];
            String path = target;
            Map<String, String> query = new HashMap<>();
            int q = target.indexOf('?');
            if (q >= 0) {
                path = target.substring(0, q);
                for (String kv : target.substring(q + 1).split("&")) {
                    String[] p = kv.split("=", 2);
                    query.put(dec(p[0]), p.length > 1 ? dec(p[1]) : "");
                }
            }
            String ip = s.getInetAddress().getHostAddress();
            route(new Request(parts[0], dec(path), query, headers, in, ip), out);
            out.flush();
        } catch (IOException e) {
            Log.LOG.debug("Connexion interrompue", e);
        }
    }

    private void route(Request r, OutputStream out) throws IOException {
        try {
            if (r.method().equals("GET") && (r.path().equals("/") || r.path().equals("/index.html"))) {
                sendResource(out, "/assets/citizenmodsadmin/index.html", "text/html; charset=utf-8");
            } else if (r.method().equals("GET") && r.path().startsWith("/manifest/") && r.path().endsWith(".json")) {
                String id = r.path().substring(10, r.path().length() - 5);
                if (!store.hasServer(id)) { send(out, 404, "text/plain", "serveur inconnu"); return; }
                send(out, 200, "application/json; charset=utf-8", store.manifest(id));
            } else if (r.method().equals("GET") && r.path().equals("/launcher/news.json")) {
                send(out, 200, "application/json; charset=utf-8", store.newsPublic());
            } else if (r.method().equals("GET") && r.path().equals("/launcher/latest.json")) {
                send(out, 200, "application/json; charset=utf-8", store.launcherLatest());
            } else if ((r.method().equals("GET") || r.method().equals("HEAD")) && r.path().equals("/launcher/CitizenLauncher.exe")) {
                servePath(r, out, store.launcherExe());
            } else if ((r.method().equals("GET") || r.method().equals("HEAD")) && r.path().startsWith("/files/")) {
                serveFile(r, out);
            } else if (r.path().startsWith("/api/")) {
                api(r, out);
            } else {
                send(out, 404, "text/plain", "introuvable");
            }
        } catch (Exception e) {
            Log.LOG.warn("Erreur sur {}", r.path(), e);
            json(out, 500, err("erreur du serveur : " + e.getMessage()));
        }
    }

    private void api(Request r, OutputStream out) throws IOException {
        if (r.path().equals("/api/login") && r.method().equals("POST")) {
            int[] f = failures.computeIfAbsent(r.ip(), k -> new int[]{0, 0});
            long now = System.currentTimeMillis() / 1000;
            if (f[0] >= 8 && now - f[1] < 600) { json(out, 429, err("trop d'essais, réessaie dans 10 minutes")); return; }
            JsonObject body = GSON.fromJson(readBody(r, 4096), JsonObject.class);
            String pw = body != null && body.has("password") ? body.get("password").getAsString() : "";
            if (!MessageDigest.isEqual(pw.getBytes(StandardCharsets.UTF_8), settings.password.getBytes(StandardCharsets.UTF_8))) {
                f[0]++; f[1] = (int) now;
                json(out, 401, err("mot de passe incorrect"));
                return;
            }
            failures.remove(r.ip());
            byte[] b = new byte[24];
            new SecureRandom().nextBytes(b);
            String token = HexFormat.of().formatHex(b);
            sessions.put(token, System.currentTimeMillis() + 12 * 3600_000L);
            JsonObject o = new JsonObject();
            o.addProperty("ok", true);
            o.addProperty("token", token);
            json(out, 200, o);
            return;
        }
        // Tout le reste demande une session valide.
        Long exp = sessions.get(r.header("x-token"));
        if (exp == null || exp < System.currentTimeMillis()) { json(out, 401, err("session expirée, reconnecte-toi")); return; }

        String id = r.query().getOrDefault("server", "");
        switch (r.path()) {
            case "/api/state" -> {
                JsonObject o = new JsonObject();
                o.addProperty("ok", true);
                o.addProperty("public_url", settings.publicUrl);
                JsonArray arr = new JsonArray();
                for (var e : settings.servers.entrySet()) {
                    JsonObject srv = new JsonObject();
                    srv.addProperty("id", e.getKey());
                    srv.addProperty("name", e.getValue());
                    srv.add("meta", store.meta(e.getKey()));
                    srv.addProperty("manifest", settings.publicUrl + "/manifest/" + e.getKey() + ".json");
                    JsonArray files = new JsonArray();
                    for (Store.Entry f : store.list(e.getKey())) {
                        JsonObject fo = new JsonObject();
                        fo.addProperty("dir", f.dir());
                        fo.addProperty("name", f.name());
                        fo.addProperty("size", f.size());
                        fo.addProperty("sha256", f.sha256());
                        fo.addProperty("modified", f.modified());
                        files.add(fo);
                    }
                    srv.add("files", files);
                    arr.add(srv);
                }
                o.add("servers", arr);
                json(out, 200, o);
            }
            case "/api/upload" -> {
                if (!r.method().equals("PUT") && !r.method().equals("POST")) { json(out, 405, err("méthode refusée")); return; }
                String dir = r.query().getOrDefault("dir", "mods");
                String name = r.query().getOrDefault("name", "");
                long len = r.length();
                if (len <= 0 || len > MAX_UPLOAD) { json(out, 413, err("fichier vide ou trop gros (1 Go max)")); return; }
                if (store.resolve(id, dir, name) == null) { json(out, 400, err("nom de fichier ou dossier refusé : " + name)); return; }
                if (dir.equals("mods") && !name.toLowerCase(Locale.ROOT).endsWith(".jar")) { json(out, 400, err("un mod doit être un fichier .jar")); return; }
                store.save(id, dir, name, r.body(), len);
                json(out, 200, ok());
            }
            case "/api/delete" -> {
                store.remove(id, r.query().getOrDefault("dir", ""), r.query().getOrDefault("name", ""));
                json(out, 200, ok());
            }
            case "/api/versions" -> {
                JsonObject body = GSON.fromJson(readBody(r, 4096), JsonObject.class);
                String mc = body.get("minecraft").getAsString().trim();
                String nf = body.get("neoforge").getAsString().trim();
                if (!mc.matches("[0-9.]{3,12}") || !nf.matches("[0-9.]{3,16}(-beta)?")) { json(out, 400, err("version invalide")); return; }
                store.setVersions(id, mc, nf, body.has("force") && body.get("force").getAsBoolean());
                json(out, 200, ok());
            }
            case "/api/bump" -> {
                store.bump(id, "mise à jour forcée par l'admin");
                json(out, 200, ok());
            }
            case "/api/news" -> {
                JsonObject o = ok();
                o.add("data", store.news());
                o.addProperty("public", settings.publicUrl + "/launcher/news.json");
                json(out, 200, o);
            }
            case "/api/news/add" -> {
                JsonObject b = GSON.fromJson(readBody(r, 16384), JsonObject.class);
                String title = b.has("title") ? b.get("title").getAsString().trim() : "";
                String text = b.has("text") ? b.get("text").getAsString().trim() : "";
                String server = b.has("server") ? b.get("server").getAsString() : "all";
                String type = b.has("type") ? b.get("type").getAsString() : "info";
                if (title.isEmpty() || title.length() > 120) { json(out, 400, err("titre obligatoire (120 caractères max)")); return; }
                if (text.length() > 1000) { json(out, 400, err("texte trop long (1000 caractères max)")); return; }
                if (!type.matches("info|evenement|maintenance|maj")) type = "info";
                store.addNews(server, type, title, text);
                json(out, 200, ok());
            }
            case "/api/news/delete" -> {
                store.deleteNews(r.query().getOrDefault("id", ""));
                json(out, 200, ok());
            }
            case "/api/news/annonce" -> {
                JsonObject b = GSON.fromJson(readBody(r, 8192), JsonObject.class);
                String text = b.has("text") ? b.get("text").getAsString().trim() : "";
                String type = b.has("type") ? b.get("type").getAsString() : "info";
                if (text.length() > 300) { json(out, 400, err("annonce trop longue (300 caractères max)")); return; }
                if (!type.matches("info|evenement|maintenance|maj")) type = "info";
                store.setAnnonce(text, type);
                json(out, 200, ok());
            }
            case "/api/launcher" -> {
                JsonObject o = ok();
                o.add("launcher", GSON.fromJson(store.launcherLatest(), JsonObject.class));
                o.addProperty("journal", store.launcherJournal());
                o.addProperty("public", settings.publicUrl + "/launcher/latest.json");
                json(out, 200, o);
            }
            case "/api/launcher/upload" -> {
                String version = r.query().getOrDefault("version", "").trim();
                long len = r.length();
                if (!version.matches("[0-9]+(\\.[0-9]+){1,3}")) { json(out, 400, err("numéro de version invalide (ex. 3.0.9)")); return; }
                if (len <= 0 || len > 200L * 1024 * 1024) { json(out, 413, err("fichier vide ou trop gros")); return; }
                store.saveLauncher(r.body(), len, version, r.query().getOrDefault("notes", ""), "1".equals(r.query().get("mandatory")));
                json(out, 200, ok());
            }
            case "/api/launcher/github" -> {
                JsonObject body = GSON.fromJson(readBody(r, 8192), JsonObject.class);
                String notes = body != null && body.has("notes") ? body.get("notes").getAsString() : "";
                boolean mandatory = body != null && body.has("mandatory") && body.get("mandatory").getAsBoolean();
                String v = store.importLauncherFromGitHub("yann62155-collab/citizenlauncher", notes, mandatory);
                JsonObject o = ok();
                o.addProperty("version", v);
                json(out, 200, o);
            }
            case "/api/launcher/info" -> {
                JsonObject body = GSON.fromJson(readBody(r, 8192), JsonObject.class);
                store.setLauncherInfo(body.has("notes") ? body.get("notes").getAsString() : "", body.has("mandatory") && body.get("mandatory").getAsBoolean());
                json(out, 200, ok());
            }
            case "/api/journal" -> {
                JsonObject o = ok();
                o.addProperty("journal", store.journal(id));
                json(out, 200, o);
            }
            default -> json(out, 404, err("action inconnue"));
        }
    }

    // ---------- Téléchargements publics ----------

    private void serveFile(Request r, OutputStream out) throws IOException {
        String[] p = r.path().substring(7).split("/", 3);
        if (p.length < 3) { send(out, 404, "text/plain", "introuvable"); return; }
        if (p[1].equals("_serveur")) {
            servePath(r, out, store.resolveShared(p[0], p[2]));
            return;
        }
        servePath(r, out, store.resolve(p[0], p[1], p[2]));
    }

    private void servePath(Request r, OutputStream out, Path f) throws IOException {
        if (f == null || !Files.isRegularFile(f)) { send(out, 404, "text/plain", "introuvable"); return; }
        long size = Files.size(f);
        long start = 0;
        String range = r.header("range");
        if (range.startsWith("bytes=")) {
            try { start = Long.parseLong(range.substring(6, range.indexOf('-'))); } catch (Exception ignored) { }
            if (start >= size) {
                out.write(("HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */" + size + "\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
                return;
            }
        }
        String head = (start > 0 ? "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes " + start + "-" + (size - 1) + "/" + size + "\r\n" : "HTTP/1.1 200 OK\r\n")
                + "Content-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: " + (size - start) + "\r\nConnection: close\r\n\r\n";
        out.write(head.getBytes(StandardCharsets.US_ASCII));
        if (r.method().equals("HEAD")) return;
        try (InputStream in = Files.newInputStream(f)) {
            in.skipNBytes(start);
            in.transferTo(out);
        }
    }

    // ---------- Outils ----------

    private static String readLine(InputStream in) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        int c;
        while ((c = in.read()) >= 0) {
            if (c == '\n') break;
            if (c != '\r') b.write(c);
            if (b.size() > 16384) throw new IOException("ligne trop longue");
        }
        return c < 0 && b.size() == 0 ? null : b.toString(StandardCharsets.UTF_8);
    }

    private static String readBody(Request r, int max) throws IOException {
        long len = Math.min(r.length(), max);
        return new String(r.body().readNBytes((int) len), StandardCharsets.UTF_8);
    }

    private static String dec(String s) {
        try { return URLDecoder.decode(s.replace("+", "%2B"), StandardCharsets.UTF_8); } catch (Exception e) { return s; }
    }

    private static JsonObject ok() {
        JsonObject o = new JsonObject();
        o.addProperty("ok", true);
        return o;
    }

    private static JsonObject err(String msg) {
        JsonObject o = new JsonObject();
        o.addProperty("ok", false);
        o.addProperty("error", msg);
        return o;
    }

    private static void json(OutputStream out, int code, JsonObject o) throws IOException {
        send(out, code, "application/json; charset=utf-8", GSON.toJson(o));
    }

    private static void send(OutputStream out, int code, String type, String body) throws IOException {
        byte[] b = body.getBytes(StandardCharsets.UTF_8);
        String reason = switch (code) { case 200 -> "OK"; case 401 -> "Unauthorized"; case 404 -> "Not Found"; case 429 -> "Too Many Requests"; default -> "Error"; };
        out.write(("HTTP/1.1 " + code + " " + reason + "\r\nContent-Type: " + type + "\r\nContent-Length: " + b.length
                + "\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
        out.write(b);
    }

    private void sendResource(OutputStream out, String res, String type) throws IOException {
        try (InputStream in = PanelServer.class.getResourceAsStream(res)) {
            if (in == null) { send(out, 500, "text/plain", "page introuvable"); return; }
            send(out, 200, type, new String(in.readAllBytes(), StandardCharsets.UTF_8));
        }
    }
}
