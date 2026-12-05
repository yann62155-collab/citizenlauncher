package fr.citizen.modsadmin;

import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Properties;

/** Réglages lus dans config/citizenmodsadmin.properties (créé au premier démarrage). */
public final class Settings {
    public final int port;
    public final String password;
    /** Adresse vue par les joueurs, utilisée dans les liens de téléchargement. */
    public final String publicUrl;
    /** id -> nom affiché, dans l'ordre. */
    public final Map<String, String> servers;

    private Settings(int port, String password, String publicUrl, Map<String, String> servers) {
        this.port = port;
        this.password = password;
        this.publicUrl = publicUrl.endsWith("/") ? publicUrl.substring(0, publicUrl.length() - 1) : publicUrl;
        this.servers = servers;
    }

    public static Settings load(Path file) throws IOException {
        Properties p = new Properties();
        if (Files.exists(file)) {
            try (Reader r = Files.newBufferedReader(file, StandardCharsets.UTF_8)) {
                p.load(r);
            }
        }
        boolean changed = false;
        if (p.getProperty("port") == null) { p.setProperty("port", "30110"); changed = true; }
        if (p.getProperty("mot_de_passe") == null || p.getProperty("mot_de_passe").isBlank()) {
            p.setProperty("mot_de_passe", randomPassword()); changed = true;
        }
        if (p.getProperty("url_publique") == null) { p.setProperty("url_publique", "http://mc312.boxtoplay.com:30110"); changed = true; }
        if (p.getProperty("serveurs") == null) { p.setProperty("serveurs", "citizen=CITIZEN;thelastday=THE LAST DAY"); changed = true; }
        if (changed) {
            Files.createDirectories(file.getParent());
            try (Writer w = Files.newBufferedWriter(file, StandardCharsets.UTF_8)) {
                p.store(w, "Citizen Mods Admin - panneau web des mods du Citizen Launcher\n"
                        + "mot_de_passe : pour se connecter au panneau. url_publique : adresse vue par les joueurs.\n"
                        + "serveurs : id=Nom;id=Nom (l'id doit correspondre a celui du launcher).");
            }
        }
        Map<String, String> servers = new LinkedHashMap<>();
        for (String part : p.getProperty("serveurs").split(";")) {
            String[] kv = part.split("=", 2);
            String id = kv[0].trim().toLowerCase();
            if (id.matches("[a-z0-9_-]{1,32}")) servers.put(id, kv.length > 1 ? kv[1].trim() : id);
        }
        return new Settings(Integer.parseInt(p.getProperty("port").trim()), p.getProperty("mot_de_passe").trim(),
                p.getProperty("url_publique").trim(), servers);
    }

    private static String randomPassword() {
        String alphabet = "abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        SecureRandom r = new SecureRandom();
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < 12; i++) sb.append(alphabet.charAt(r.nextInt(alphabet.length())));
        return sb.toString();
    }
}
