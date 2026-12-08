import type { Cloudflared } from "../types/Cloudflared";

export default {
    title: "Tunnel Cloudflared",
    startTunnel: "Démarrer",
    stopTunnel: "Arrêter",
    process: "Processus",
    tunnel: "Tunnel",
    processState: {
        stopped: "Inactif",
        starting: "Démarrage…",
        running: "Actif",
        stopping: "Arrêt en cours…",
        not_found: "cloudflared introuvable : installez-le ou indiquez son chemin dans Configuration",
        error: "Erreur",
    },
    tunnelState: {
        none: "",
        connecting: "Connexion…",
        connected: "Connecté ({n})",
        disconnected: "Déconnecté",
    },
    errorToast: "Erreur du tunnel : {message}",
    setupHint: "Ajoutez le jeton du tunnel dans Configuration pour démarrer le tunnel",
} satisfies Cloudflared;
