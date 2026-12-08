import type { DNS } from "../types/DNS";

export default {
    title: "Enregistrements DNS",
    inPrivate: "Navigation privée",
    setupHint: "Ajoutez votre jeton d'API Cloudflare et l'ID de zone dans Configuration pour lister vos enregistrements DNS",
    privateUnavailable: "Le mode privé n'est pas disponible pour Safari",
    copied: "{name} copié",
    openError: "Impossible d'ouvrir {name} : {error}",
    table: {
        name: "Origine",
    },
} satisfies DNS;
