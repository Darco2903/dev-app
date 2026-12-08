export type Cloudflared = {
    title: string;
    startTunnel: string;
    stopTunnel: string;
    process: string;
    tunnel: string;
    processState: {
        stopped: string;
        starting: string;
        running: string;
        stopping: string;
        not_found: string;
        error: string;
    };
    tunnelState: {
        none: string;
        connecting: string;
        connected: string;
        disconnected: string;
    };
    errorToast: string;
    setupHint: string;
};
