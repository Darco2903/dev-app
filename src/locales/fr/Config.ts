import type { Config } from "../types/Config";

export default {
    title: "Configuration",
    saveButton: "Sauvegarder",
    cancelButton: "Annuler",
    saveSuccess: "Configuration sauvegardée",
    saveError: "Échec de la sauvegarde",
    tunnelSection: "Tunnel",
    tunnelToken: "Jeton du tunnel",
    cloudflaredPath: "Chemin de cloudflared",
    pathAuto: "Auto : {path}",
    pathNotFound: "Introuvable",
    autoStart: "Démarrer le tunnel à l'ouverture",
    appliesOnRestart: "Pris en compte au prochain démarrage du tunnel",
    apiSection: "API Cloudflare (DNS)",
} satisfies Config;
