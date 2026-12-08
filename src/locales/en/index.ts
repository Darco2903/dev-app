import type { LocalesSchema } from "../types";

import * as Common from "./common";
import NavBar from "./NavBar";
import Cloudflared from "./Cloudflared";
import DNS from "./DNS";
import Config from "./Config";
import Settings from "./Settings";

export default {
    common: {
        locale: Common.localeTL,
        theme: Common.themeTL,
        refresh: Common.refreshTL,
        confirm: Common.confirm,
        tray: Common.trayTL,
    },
    navBar: NavBar,
    cloudflared: Cloudflared,
    dns: DNS,
    config: Config,
    settings: Settings,
} satisfies LocalesSchema;
