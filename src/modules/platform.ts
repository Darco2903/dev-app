export type Platform = "windows" | "macos" | "linux";

/** OS the app runs on, from the webview's user agent (WebView2, WKWebView, WebKitGTK). */
export function detectPlatform(): Platform {
    const ua = navigator.userAgent;
    if (ua.includes("Windows")) return "windows";
    if (ua.includes("Macintosh") || ua.includes("Mac OS X")) return "macos";
    return "linux";
}
