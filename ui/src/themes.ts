import type { ITheme } from "@xterm/xterm";
const t = (background: string, foreground: string, cursor: string, c: string): ITheme => {
  const [black, red, green, yellow, blue, magenta, cyan, white, brightBlack, brightRed, brightGreen, brightYellow, brightBlue, brightMagenta, brightCyan, brightWhite] = c.split(" ").map((x) => "#" + x);
  return { background, foreground, cursor, cursorAccent: background, selectionBackground: foreground + "44", black, red, green, yellow, blue, magenta, cyan, white, brightBlack, brightRed, brightGreen, brightYellow, brightBlue, brightMagenta, brightCyan, brightWhite };
};
export const TERM_THEMES: Record<string, [string, ITheme]> = {
  sonda: ["TFT", t("#0e0e10", "#dedcdf", "#c46165", "232327 e5736f 6fbf8b dcb062 7ba3d6 b78bc9 6fb5b8 dedcdf 74717a f0918d 8fd6a8 ecc886 9dbde6 cda6dc 90cdd0 ffffff")],
  petroleo: ["Petróleo", t("#0b151a", "#d5e2e6", "#2dd4bf", "1b2a31 f0716f 5fd38d e8b95b 6aa8f7 c792ea 45cfc4 d5e2e6 5b7480 ff8f8c 7ee7a8 f7cf7c 8cc0ff dcb0f7 6be5da ffffff")],
  preto: ["Preto", t("#000000", "#e6e6e6", "#ffffff", "000000 ff5c57 3ddc84 ffcb6b 5ca7ff d787ff 34d5e0 e6e6e6 6b6b6b ff7d79 6ff0a7 ffdd94 8cc2ff e5adff 74e9f0 ffffff")],
  noite: ["Noite", t("#1a1b26", "#c0caf5", "#c0caf5", "15161e f7768e 9ece6a e0af68 7aa2f7 bb9af7 7dcfff a9b1d6 565f89 ff899d b0dd7f f0c27d 92b4ff cbb0ff 9adcff ffffff")],
  mata: ["Mata", t("#0f1a12", "#cfe3d0", "#8bd17c", "17241a e27d74 8bd17c d9bf6d 7fb2d9 c39bd3 72cdb8 cfe3d0 5d7a62 f0978f a5e397 ead58c 9dc7e8 d6b5e3 92e0ce ffffff")],
  claro: ["Claro", t("#fbfcfc", "#1d2b30", "#0f766e", "1d2b30 b91c1c 157347 8a5a00 1d5fc4 8b2fb8 0b7285 5f7178 60737b d03030 1a8a55 a16a00 2f74dd a045cc 0f8aa0 1d2b30")],
  areia: ["Areia", t("#fdf6e3", "#4a5a61", "#b58900", "073642 c4302b 6a7d00 9a7400 1f74b3 b52b72 1f847c 586e75 657b83 cb4b16 6a7d00 9a7400 1f74b3 5f64b8 1f847c 002b36")],
};
export interface Prefs { ui: "escuro" | "petroleo" | "claro" | "grafite"; term: string; font: number; colors: boolean; confirmPaste: boolean; sidebar: number; sidebarOpen: boolean }
const DEF: Prefs = { ui: "escuro", term: "sonda", font: 14, colors: true, confirmPaste: true, sidebar: 290, sidebarOpen: true };
export const loadPrefs = (): Prefs => { try { const p = { ...DEF, ...JSON.parse(localStorage.getItem("prefs") ?? "{}") }; if (!TERM_THEMES[p.term]) p.term = "sonda"; return p; } catch { return DEF; } };
export const savePrefs = (p: Prefs) => { try { localStorage.setItem("prefs", JSON.stringify(p)); } catch { /* sem armazenamento: vale só nesta abertura */ } };
