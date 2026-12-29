import { Channel, invoke } from "@tauri-apps/api/core";
export type Protocol = "ssh" | "telnet";
export interface Folder { id: number; name: string; parentId: number | null; position: number | null }
export interface Host { id: number; address: string; port: number; protocol: Protocol; credentialId: number | null; folderId: number | null; name: string | null; detectedName: string | null; legacy: boolean; history: boolean; lastUsedAt: number | null }
export interface Tree { folders: Folder[]; hosts: Host[]; shortcuts: { folderId: number; hostId: number }[] }
export interface Credential { id: number; name: string; username: string; telnet: boolean; afterLogin: string | null; keyPath: string | null; groupId: number | null; hasPassword: boolean; hasEnable: boolean; hosts: number }
export interface Group { id: number; name: string }
export interface Creds { credentials: Credential[]; groups: Group[] }
export interface HistoryEntry { id: number; startedAt: number; endedAt: number; bytes: number }
export interface Item { address: string; port: number; protocol: Protocol; name: string | null; folder: string[] }
export type State =
  | { type: "hostKey"; address: string; port: number; algorithm: string; fingerprint: string; previous: string | null }
  | { type: "login"; reason: string | null; telnet: boolean }
  | { type: "connected"; hostId: number | null }
  | { type: "name"; name: string; saved: string | null }
  | { type: "notice"; text: string }
  | { type: "recording"; on: boolean }
  | { type: "error"; kind: string; message: string }
  | { type: "exit"; message: string; lost: boolean };
export interface Serial { path: string; baud: number; data: number; parity: string; stop: number; flow: string; pause: number }
export type Spec =
  | { kind: "ssh" | "telnet"; address: string; port: number }
  | ({ kind: "serial" } & Serial)
  | { kind: "local"; shell: string }
  | { kind: "net"; command: string | null };
export const call = <T = void>(cmd: string, args?: Record<string, unknown>) => invoke<T>(cmd, args);
export const openSession = (open: Record<string, unknown>, on: (m: ArrayBuffer | State) => void) => {
  const out = new Channel<ArrayBuffer | State>();
  out.onmessage = on;
  return invoke<number>("session_open", { open, out });
};
export const serialText = (s: Serial) => `${s.path}, ${s.baud} ${s.data}${{ none: "N", even: "E", odd: "O" }[s.parity] ?? "?"}${s.stop}`;
export const label = (h: Host) => h.name ?? h.detectedName ?? h.address;
export const at = (address: string, port: number, protocol: string) => (address.includes(":") ? `[${address}]` : address) + (port === (protocol === "ssh" ? 22 : 23) ? "" : `:${port}`);
/** "10.0.0.1", "10.0.0.1:2222", "[2001:db8::1]:22", "admin@10.0.0.1" */
export function parseTarget(s: string, protocol: Protocol): { address: string; port: number } | null {
  let t = s.trim().replace(/^(ssh|telnet)(:\/\/|\s+)/i, "").replace(/^[^@\s]+@/, "").replace(/\/+$/, "");
  let port = protocol === "ssh" ? 22 : 23;
  const m = /^\[([^\]]+)\](?::(\d+))?$/.exec(t) ?? /^([^:\s]+)(?::|\s+)(\d+)$/.exec(t);
  if (m) { t = m[1]; if (m[2]) port = Number(m[2]); }
  if (!/^[\w.\-:%]+$/.test(t) || t.startsWith("-") || port < 1 || port > 65535) return null;
  return { address: t.toLowerCase(), port };
}
