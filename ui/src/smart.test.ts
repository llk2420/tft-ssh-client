import { expect, test } from "vitest";
import { parseTarget } from "./api";
import { LIBRARY, detectVendor, fieldsOf, FIELDS, fill, search } from "./library";
import { asInfo, cleanPaste, colorize, hidden, ipInfo, macInfo, stripAnsi, tokens } from "./smart";
test("endereços da barra", () => {
  expect(parseTarget("10.0.0.1", "ssh")).toEqual({ address: "10.0.0.1", port: 22 });
  expect(parseTarget("ssh admin@R1.local:2222", "ssh")).toEqual({ address: "r1.local", port: 2222 });
  expect(parseTarget("[2001:db8::1]:2200", "ssh")).toEqual({ address: "2001:db8::1", port: 2200 });
  expect(parseTarget("2001:db8::1", "telnet")).toEqual({ address: "2001:db8::1", port: 23 });
  expect(parseTarget("10.0.0.1:99999", "ssh")).toBeNull();
  expect(parseTarget("a b c", "ssh")).toBeNull();
});
test("cores não mudam o texto", () => {
  const s = "Gi0/1 10.0.0.1 YES up down 00:11:22:33:44:55\r\n";
  expect(stripAnsi(colorize(s))).toBe(s);
  expect(colorize(s)).toContain("\x1b[32mup\x1b[39m");
  expect(colorize("\x1b[31mup")).toBe("\x1b[31mup");
});
test("IP, AS e MAC", async () => {
  expect(ipInfo("100.100.1.1")).toMatch(/CGNAT/); expect(ipInfo("8.8.8.8")).toBe("IP público"); expect(ipInfo("224.0.0.5")).toBe("Multicast"); expect(ipInfo("192.168.1.1")).toMatch(/privado/);
  expect(asInfo(65001)).toBe("AS privado"); expect(asInfo(15169)).toBe("AS público");
  expect(await macInfo("0000.0c12.3456")).toMatch(/cisco/i); expect(await macInfo("02:00:00:00:00:01")).toMatch(/software/);
  expect(tokens("via 10.0.0.1, AS 65001 v1.2.3.4.5 0011.2233.4455").map((t) => t.kind)).toEqual(["ip", "mac", "as"]);
});
test("biblioteca completa e segura", () => {
  for (const e of LIBRARY) for (const c of Object.values(e.cmd)) { for (const f of fieldsOf(c)) expect(FIELDS[f], `${e.title}: ${f}`).toBeTruthy(); expect(c).toMatch(/^(show|display|ping|tracert|traceroute|\/ping|\/tool traceroute|\/[a-z ]+ (print|monitor))\b[^\n;]*$/); }
  expect(fill("ping {ip}", { ip: "1.1.1.1\nreload" })).toBe("ping 1.1.1.1reload");
  expect(search("sinal optica", "ios")[0].title).toBe("Sinal óptico do módulo");
});
test("fabricante pelo prompt", () => {
  for (const [p, v] of [["R1#", "ios"], ["RP/0/RSP0/CPU0:A9K#", "xr"], ["<NE40>", "vrp"], ["[~NE40-ae1]", "vrp"], ["[admin@MikroTik] >", "ros"], ["lab@vmx>", "junos"], ["* X670.1 #", "exos"], ["MA5800-X7(config)#", "olt"]]) expect(detectVendor(p, ""), p).toBe(v);
  expect(detectVendor("user@srv:~$", "")).toBeNull();
});
test("colar", () => { expect(hidden("show\u200b ver")).toBe(1); expect(cleanPaste("a\u200b\r\nb\u00a0c")).toBe("a\nb c"); });
