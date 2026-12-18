package fr.citizen.modsadmin;

import net.neoforged.api.distmarker.Dist;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.loading.FMLPaths;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.server.ServerStartedEvent;
import net.neoforged.neoforge.event.server.ServerStoppingEvent;

/**
 * Citizen Mods Admin : panneau web sur le port 30110 (réglable) pour publier ce que le
 * Citizen Launcher installe chez les joueurs, séparément pour chaque serveur.
 * Ne s'exécute que sur un serveur dédié ; les joueurs n'ont pas besoin de ce mod.
 */
@Mod(value = CitizenModsAdmin.MOD_ID, dist = Dist.DEDICATED_SERVER)
public final class CitizenModsAdmin {
    public static final String MOD_ID = "citizenmodsadmin";
    private static final org.slf4j.Logger LOG = Log.LOG;
    private static PanelServer panel;

    public CitizenModsAdmin(IEventBus modBus) {
        NeoForge.EVENT_BUS.addListener(ServerStartedEvent.class, e -> start());
        NeoForge.EVENT_BUS.addListener(ServerStoppingEvent.class, e -> stop());
    }

    private static synchronized void start() {
        if (panel != null) return;
        try {
            Settings settings = Settings.load(FMLPaths.CONFIGDIR.get().resolve("citizenmodsadmin.properties"));
            Store store = new Store(FMLPaths.GAMEDIR.get().resolve("citizen-launcher"), settings);
            store.setServerConfig(FMLPaths.CONFIGDIR.get());
            panel = new PanelServer(settings, store);
            panel.start();
            LOG.info("Panneau des mods du launcher : {} (mot de passe dans config/citizenmodsadmin.properties)", settings.publicUrl);
        } catch (Exception ex) {
            LOG.error("Impossible de démarrer le panneau des mods du launcher", ex);
        }
    }

    private static synchronized void stop() {
        if (panel != null) {
            panel.stop();
            panel = null;
        }
    }
}
