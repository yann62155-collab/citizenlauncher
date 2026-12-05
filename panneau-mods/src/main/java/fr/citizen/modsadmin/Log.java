package fr.citizen.modsadmin;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Journal du mod (classe séparée pour pouvoir tester le panneau hors de Minecraft). */
public final class Log {
    private Log() {}
    public static final Logger LOG = LoggerFactory.getLogger("CitizenModsAdmin");
}
