import type { DNS } from "../types/DNS";

export default {
    title: "DNS Records",
    inPrivate: "In Private",
    setupHint: "Add your Cloudflare API token and zone ID in Config to list your DNS records",
    privateUnavailable: "Private mode isn't available for Safari",
    copied: "Copied {name}",
    openError: "Couldn't open {name}: {error}",
    table: {
        name: "Origin",
    },
} satisfies DNS;
