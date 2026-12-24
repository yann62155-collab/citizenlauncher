import fr.citizen.modsadmin.*;
import java.net.URI;
import java.net.http.*;
import java.nio.file.*;

/** Test du panneau hors de Minecraft : connexion, envoi, manifeste, reprise, retrait. Lancé par GitHub Actions. */
public class Harness {
    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError("ÉCHEC : " + what);
        System.out.println("ok : " + what);
    }
    public static void main(String[] a) throws Exception {
        Path tmp = Files.createTempDirectory("cma");
        Path cfg = tmp.resolve("config.properties");
        Files.writeString(cfg, "port=30199\nmot_de_passe=secret\nurl_publique=http://127.0.0.1:30199\nserveurs=citizen=CITIZEN;thelastday=THE LAST DAY\n");
        Settings s = Settings.load(cfg);
        Store store = new Store(tmp.resolve("data"), s);
        Path srvCfg = tmp.resolve("srvconfig");
        Files.createDirectories(srvCfg.resolve("easy_npc/skin/humanoid"));
        byte[] skin = new byte[4096];
        new java.util.Random(2).nextBytes(skin);
        Files.write(srvCfg.resolve("easy_npc/skin/humanoid/c9b0b0d2-40a5-3ceb-961d-08585ade83be.png"), skin);
        Files.writeString(srvCfg.resolve("secret.properties"), "mot_de_passe=secret");
        store.setServerConfig(srvCfg);
        PanelServer p = new PanelServer(s, store);
        p.start();
        HttpClient c = HttpClient.newHttpClient();
        String base = "http://127.0.0.1:30199";
        var page = c.send(HttpRequest.newBuilder(URI.create(base + "/")).build(), HttpResponse.BodyHandlers.ofString());
        check(page.statusCode() == 200 && page.body().contains("Panneau des mods"), "page d'admin servie");
        var bad = c.send(HttpRequest.newBuilder(URI.create(base + "/api/login")).POST(HttpRequest.BodyPublishers.ofString("{\"password\":\"x\"}")).build(), HttpResponse.BodyHandlers.ofString());
        check(bad.statusCode() == 401, "mauvais mot de passe refusé");
        var login = c.send(HttpRequest.newBuilder(URI.create(base + "/api/login")).POST(HttpRequest.BodyPublishers.ofString("{\"password\":\"secret\"}")).build(), HttpResponse.BodyHandlers.ofString());
        String token = login.body().replaceAll(".*\"token\":\"([0-9a-f]+)\".*", "$1");
        check(login.statusCode() == 200 && token.length() == 48, "connexion");
        var noauth = c.send(HttpRequest.newBuilder(URI.create(base + "/api/state")).build(), HttpResponse.BodyHandlers.ofString());
        check(noauth.statusCode() == 401, "API protégée");
        byte[] jar = new byte[200_000];
        new java.util.Random(1).nextBytes(jar);
        var up = c.send(HttpRequest.newBuilder(URI.create(base + "/api/upload?server=thelastday&dir=mods&name=" + java.net.URLEncoder.encode("Mon Mod+1.jar", "UTF-8").replace("+", "%20").replace("%20Mod%201", "%20Mod%2B1")))
                .header("X-Token", token).PUT(HttpRequest.BodyPublishers.ofByteArray(jar)).build(), HttpResponse.BodyHandlers.ofString());
        check(up.statusCode() == 200, "envoi d'un mod pour THE LAST DAY : " + up.body());
        var evil = c.send(HttpRequest.newBuilder(URI.create(base + "/api/upload?server=thelastday&dir=mods&name=..%2F..%2Fx.jar"))
                .header("X-Token", token).PUT(HttpRequest.BodyPublishers.ofByteArray(new byte[3])).build(), HttpResponse.BodyHandlers.ofString());
        check(evil.statusCode() == 400, "chemin « .. » refusé");
        var m1 = c.send(HttpRequest.newBuilder(URI.create(base + "/manifest/thelastday.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(m1.body().contains("mods/Mon Mod+1.jar") && m1.body().contains("\"version\": \"1.1\""), "manifeste THE LAST DAY : " + m1.body());
        var m2 = c.send(HttpRequest.newBuilder(URI.create(base + "/manifest/citizen.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(!m2.body().contains("Mon Mod"), "CITIZEN séparé de THE LAST DAY");
        check(m2.body().contains("config/easy_npc/skin/humanoid/c9b0b0d2-40a5-3ceb-961d-08585ade83be.png") && m2.body().contains("+s"), "skins des PNJ du serveur dans le manifeste CITIZEN");
        check(!m1.body().contains("easy_npc"), "skins non envoyés à THE LAST DAY");
        String skinUrl = m2.body().replaceAll("(?s).*\"url\": \"([^\"]+_serveur[^\"]+)\".*", "$1");
        var sk = c.send(HttpRequest.newBuilder(URI.create(skinUrl)).build(), HttpResponse.BodyHandlers.ofByteArray());
        check(sk.statusCode() == 200 && java.util.Arrays.equals(sk.body(), skin), "skin téléchargé");
        var leak = c.send(HttpRequest.newBuilder(URI.create(base + "/files/citizen/_serveur/secret.properties")).build(), HttpResponse.BodyHandlers.ofString());
        var leak2 = c.send(HttpRequest.newBuilder(URI.create(base + "/files/citizen/_serveur/easy_npc/skin/..%2F..%2Fsecret.properties")).build(), HttpResponse.BodyHandlers.ofString());
        check(leak.statusCode() == 404 && leak2.statusCode() == 404, "le reste de config/ n'est pas accessible");
        String url = m1.body().replaceAll("(?s).*\"url\": \"([^\"]+)\".*", "$1");
        var full = c.send(HttpRequest.newBuilder(URI.create(url)).build(), HttpResponse.BodyHandlers.ofByteArray());
        check(java.util.Arrays.equals(full.body(), jar), "téléchargement complet identique");
        var part = c.send(HttpRequest.newBuilder(URI.create(url)).header("Range", "bytes=150000-").build(), HttpResponse.BodyHandlers.ofByteArray());
        check(part.statusCode() == 206 && part.body().length == 50_000, "reprise (Range)");
        var del = c.send(HttpRequest.newBuilder(URI.create(base + "/api/delete?server=thelastday&dir=mods&name=" + java.net.URLEncoder.encode("Mon Mod+1.jar", "UTF-8").replace("+", "%20").replace("%20Mod%201", "%20Mod%2B1")))
                .header("X-Token", token).POST(HttpRequest.BodyPublishers.noBody()).build(), HttpResponse.BodyHandlers.ofString());
        check(del.statusCode() == 200, "retrait");
        var m3 = c.send(HttpRequest.newBuilder(URI.create(base + "/manifest/thelastday.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(!m3.body().contains("\"path\": \"mods/Mon Mod+1.jar\"") && m3.body().contains("\"version\": \"1.2\""), "retiré du manifeste, nouvelle version");
        check(m3.body().matches("(?s).*\"removed\": \\[\\s*\"mods/Mon Mod\\+1.jar\"\\s*\\].*"), "mod retiré annoncé aux launchers : " + m3.body());
        // Actualités
        var n0 = c.send(HttpRequest.newBuilder(URI.create(base + "/launcher/news.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(n0.statusCode() == 200 && n0.body().contains("\"news\": []"), "aucune actualité au départ");
        var add = c.send(HttpRequest.newBuilder(URI.create(base + "/api/news/add")).header("X-Token", token)
                .POST(HttpRequest.BodyPublishers.ofString("{\"server\":\"citizen\",\"type\":\"evenement\",\"title\":\"L'Éveil du Dragon\",\"text\":\"Ce week-end !\"}")).build(), HttpResponse.BodyHandlers.ofString());
        check(add.statusCode() == 200, "publication d'une actualité : " + add.body());
        var ann = c.send(HttpRequest.newBuilder(URI.create(base + "/api/news/annonce")).header("X-Token", token)
                .POST(HttpRequest.BodyPublishers.ofString("{\"text\":\"Maintenance à 21 h\",\"type\":\"maintenance\"}")).build(), HttpResponse.BodyHandlers.ofString());
        check(ann.statusCode() == 200, "bandeau d'annonce");
        var n1 = c.send(HttpRequest.newBuilder(URI.create(base + "/launcher/news.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(n1.body().contains("L'Éveil du Dragon") && n1.body().contains("Maintenance à 21 h"), "news.json public : " + n1.body());
        var noTitle = c.send(HttpRequest.newBuilder(URI.create(base + "/api/news/add")).header("X-Token", token)
                .POST(HttpRequest.BodyPublishers.ofString("{\"title\":\"\"}")).build(), HttpResponse.BodyHandlers.ofString());
        check(noTitle.statusCode() == 400, "titre vide refusé");
        String nid = n1.body().replaceAll("(?s).*\"id\": \"([0-9a-z]+)\".*", "$1");
        var dn = c.send(HttpRequest.newBuilder(URI.create(base + "/api/news/delete?id=" + nid)).header("X-Token", token)
                .POST(HttpRequest.BodyPublishers.noBody()).build(), HttpResponse.BodyHandlers.ofString());
        var n2 = c.send(HttpRequest.newBuilder(URI.create(base + "/launcher/news.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(dn.statusCode() == 200 && !n2.body().contains("Dragon"), "actualité retirée");

        // Mise à jour du launcher
        var none = c.send(HttpRequest.newBuilder(URI.create(base + "/launcher/latest.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(none.statusCode() == 200 && none.body().contains("\"url\": \"\""), "aucun launcher publié au départ");
        var notexe = c.send(HttpRequest.newBuilder(URI.create(base + "/api/launcher/upload?version=3.0.9&mandatory=1&notes=test"))
                .header("X-Token", token).PUT(HttpRequest.BodyPublishers.ofByteArray("pas un exe".getBytes())).build(), HttpResponse.BodyHandlers.ofString());
        check(notexe.statusCode() == 500 || notexe.body().contains("programme Windows"), "fichier non .exe refusé");
        byte[] exe = new byte[50_000];
        exe[0] = 'M'; exe[1] = 'Z';
        var upl = c.send(HttpRequest.newBuilder(URI.create(base + "/api/launcher/upload?version=3.0.9&mandatory=1&notes=Nouveaut%C3%A9s"))
                .header("X-Token", token).PUT(HttpRequest.BodyPublishers.ofByteArray(exe)).build(), HttpResponse.BodyHandlers.ofString());
        check(upl.statusCode() == 200, "publication du launcher 3.0.9 : " + upl.body());
        var latest = c.send(HttpRequest.newBuilder(URI.create(base + "/launcher/latest.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(latest.body().contains("\"version\": \"3.0.9\"") && latest.body().contains("\"mandatory\": true") && latest.body().contains("Nouveautés"), "latest.json : " + latest.body());
        var got = c.send(HttpRequest.newBuilder(URI.create(base + "/launcher/CitizenLauncher.exe")).build(), HttpResponse.BodyHandlers.ofByteArray());
        check(java.util.Arrays.equals(got.body(), exe), "téléchargement du launcher identique");
        p.stop();
        System.out.println("TOUS LES TESTS DU PANNEAU SONT OK");
    }
}
