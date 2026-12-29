import type { Host } from "./api";
import { label } from "./api";
// ---- cores na saída sem cor própria
const RULES: [RegExp, string][] = [
  [/\b(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b|\b(?:[0-9a-f]{4}[.-]){2}[0-9a-f]{4}\b/gi, "35"],
  [/\b(?:\d{1,3}\.){3}\d{1,3}(?:\/\d{1,2})?\b/g, "36"],
  [/\b(?:(?:Ten|Hundred|Forty|TwentyFive|X)?Gig(?:abit|E)?(?:Ethernet)?|FastEthernet|Eth-Trunk|Bundle-Ether|Port-channel|Vlanif|Loopback|LoopBack|Tunnel|[gx]e|et|ae|irb|ether|sfp(?:-sfpplus)?)-?\d+(?:[/:.]\d+)*\b/g, "34"],
  [/\b(?:administratively down|down|inactive|failed|failure|errors?|denied|unreachable|timeout|notconnect|Idle)\b/gi, "31"],
  [/\b(?:up|established|full|active|connected|online|success(?:ful)?|enabled)\b/gi, "32"],
  [/\b(?:warning|init|exstart|2-?way|disabled|flapping)\b/gi, "33"],
];
export function colorize(s: string): string {
  if (s.length < 3 || s.includes("\x1b")) return s;
  const hit: [number, number, string][] = [];
  for (const [r, c] of RULES) for (const m of s.matchAll(r)) { const a = m.index, b = a + m[0].length; if (!hit.some(([x, y]) => a < y && b > x)) hit.push([a, b, c]); }
  if (!hit.length) return s;
  hit.sort((a, b) => a[0] - b[0]);
  let out = "", p = 0;
  for (const [a, b, c] of hit) { out += `${s.slice(p, a)}\x1b[${c}m${s.slice(a, b)}\x1b[39m`; p = b; }
  return out + s.slice(p);
}
export const stripAnsi = (s: string) => s.replace(/\x1b\[[0-9;?<>=! ]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()][A-Za-z0-9]|\x1b[=>78A-Z]|[\x00\x07\x0e\x0f]/g, "");
// ---- IP, AS e MAC
const num = (ip: string) => { const p = ip.split(".").map(Number); return p.length === 4 && p.every((n) => n >= 0 && n <= 255) ? ((p[0] << 24) | (p[1] << 16) | (p[2] << 8) | p[3]) >>> 0 : null; };
const NETS: [string, string][] = [
  ["255.255.255.255/32", "Broadcast limitado"], ["10.0.0.0/8", "IP privado (RFC 1918)"], ["172.16.0.0/12", "IP privado (RFC 1918)"], ["192.168.0.0/16", "IP privado (RFC 1918)"], ["100.64.0.0/10", "CGNAT, compartilhado pela operadora (RFC 6598)"],
  ["127.0.0.0/8", "Loopback: a própria máquina"], ["169.254.0.0/16", "Link-local: a placa não recebeu IP do DHCP"], ["192.0.2.0/24", "IP de documentação"], ["198.51.100.0/24", "IP de documentação"], ["203.0.113.0/24", "IP de documentação"],
  ["198.18.0.0/15", "Reservado para testes de desempenho"], ["224.0.0.0/4", "Multicast"], ["240.0.0.0/4", "Reservado (classe E)"], ["0.0.0.0/8", "“Esta rede”"], ["192.0.0.0/24", "Reservado (IETF)"],
];
export function ipInfo(ip: string): string | null {
  const n = num(ip.split("/")[0]);
  if (n === null) return null;
  for (const [net, t] of NETS) { const [b, l] = net.split("/"); const m = Number(l) === 0 ? 0 : (~0 << (32 - Number(l))) >>> 0; if (((n & m) >>> 0) === num(b)) return t; }
  return "IP público";
}
export function asInfo(a: number): string {
  if (a === 0 || a === 65535 || a === 4294967295) return "AS reservado";
  if (a === 23456) return "AS_TRANS: um AS de 32 bits visto por equipamento antigo";
  if ((a >= 64512 && a <= 65534) || (a >= 4200000000 && a <= 4294967294)) return "AS privado";
  if ((a >= 64496 && a <= 64511) || (a >= 65536 && a <= 65551)) return "AS de documentação";
  return "AS público";
}
let oui: Promise<Map<string, string>> | null = null;
export async function macInfo(mac: string): Promise<string> {
  const h = mac.replace(/[^0-9a-f]/gi, "").toUpperCase();
  const first = parseInt(h.slice(0, 2), 16);
  if (h === "FFFFFFFFFFFF") return "Broadcast: todos os equipamentos";
  if (first & 1) return "Multicast";
  if (first & 2) return "Definido por software (celular com MAC aleatório ou máquina virtual): não indica fabricante";
  oui ??= import("./oui.txt?raw").then((m) => { const r = new Map<string, string>(); for (const l of m.default.split("\n")) { const [n, p = ""] = l.split("\t"); for (let i = 0; i < p.length; i += 6) r.set(p.slice(i, i + 6), n); } return r; });
  return (await oui).get(h.slice(0, 6)) ?? "Fabricante não encontrado";
}
export interface Token { start: number; end: number; text: string; kind: "ip" | "mac" | "as" }
export function tokens(line: string): Token[] {
  const out: Token[] = [];
  const add = (r: RegExp, kind: Token["kind"]) => { for (const m of line.matchAll(r)) out.push({ start: m.index, end: m.index + m[0].length, text: m[0], kind }); };
  add(/(?<![\d.])(?:\d{1,3}\.){3}\d{1,3}(?![\d.]*\d)/g, "ip");
  add(/\b(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b|\b(?:[0-9a-f]{4}[.-]){2}[0-9a-f]{4}\b/gi, "mac");
  add(/\bAS ?\d{1,10}\b/g, "as");
  return out.filter((t) => t.kind !== "ip" || num(t.text) !== null);
}
export async function explain(t: Token, hosts: Host[]): Promise<string[]> {
  if (t.kind === "mac") return [await macInfo(t.text)];
  if (t.kind === "as") return [asInfo(Number(t.text.replace(/\D/g, "")))];
  const saved = hosts.filter((h) => h.address === t.text).map((h) => `Salvo como ${label(h)}`);
  return [ipInfo(t.text) ?? "", ...saved, "Ctrl+clique: pingar deste computador"].filter(Boolean);
}
// ---- colar
const HIDDEN = /[\u200b-\u200f\u202a-\u202e\u2060-\u2064\ufeff\u00ad]|[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/g;
export const hidden = (s: string) => (s.match(HIDDEN) ?? []).length;
export const cleanPaste = (s: string) => s.replace(HIDDEN, "").replace(/\u00a0/g, " ").replace(/\r\n?/g, "\n");
