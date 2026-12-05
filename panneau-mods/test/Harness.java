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
        String url = m1.body().replaceAll("(?s).*\"url\": \"([^\"]+)\".*", "$1");
        var full = c.send(HttpRequest.newBuilder(URI.create(url)).build(), HttpResponse.BodyHandlers.ofByteArray());
        check(java.util.Arrays.equals(full.body(), jar), "téléchargement complet identique");
        var part = c.send(HttpRequest.newBuilder(URI.create(url)).header("Range", "bytes=150000-").build(), HttpResponse.BodyHandlers.ofByteArray());
        check(part.statusCode() == 206 && part.body().length == 50_000, "reprise (Range)");
        var del = c.send(HttpRequest.newBuilder(URI.create(base + "/api/delete?server=thelastday&dir=mods&name=" + java.net.URLEncoder.encode("Mon Mod+1.jar", "UTF-8").replace("+", "%20").replace("%20Mod%201", "%20Mod%2B1")))
                .header("X-Token", token).POST(HttpRequest.BodyPublishers.noBody()).build(), HttpResponse.BodyHandlers.ofString());
        check(del.statusCode() == 200, "retrait");
        var m3 = c.send(HttpRequest.newBuilder(URI.create(base + "/manifest/thelastday.json")).build(), HttpResponse.BodyHandlers.ofString());
        check(!m3.body().contains("Mon Mod") && m3.body().contains("\"version\": \"1.2\""), "retiré du manifeste, nouvelle version");
        p.stop();
        System.out.println("TOUS LES TESTS DU PANNEAU SONT OK");
    }
}
