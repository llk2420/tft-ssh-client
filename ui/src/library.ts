export const VENDORS = { ios: "Cisco IOS / IOS-XE", xr: "Cisco IOS-XR", vrp: "Huawei VRP", junos: "Juniper Junos", exos: "Extreme EXOS", ros: "MikroTik RouterOS", olt: "Huawei OLT (MA56xx/MA58xx)" } as const;
export type Vendor = keyof typeof VENDORS;
export const FIELDS: Record<string, [string, string]> = {
  porta: ["Porta ou interface", "GigabitEthernet0/0/1"], texto: ["Texto procurado", "CLIENTE-X"], vlan: ["VLAN", "100"], ip: ["IP de destino", "192.0.2.10"],
  vrf: ["VRF", "GERENCIA"], origem: ["IP de origem", "10.0.0.1"], vizinho: ["IP do vizinho BGP", "192.0.2.1"], l2: ["Nome do serviço L2", "CLIENTE-X"], pon: ["Placa/slot da PON", "0/1"], ponp: ["Porta PON", "3"], ont: ["ID da ONT", "12"], serial: ["Serial da ONT", "48575443ABCD1234"],
};
export interface Entry { group: string; title: string; help: string; words: string; cmd: Partial<Record<Vendor, string>> }
const V: Vendor[] = ["ios", "xr", "vrp", "junos", "exos", "ros"];
const q = (group: string, title: string, help: string, words: string, ...c: (string | 0)[]): Entry => ({ group, title, help, words, cmd: Object.fromEntries(c.map((x, i) => [V[i], x]).filter(([, x]) => x)) });
const o = (title: string, help: string, words: string, c: string): Entry => ({ group: "OLT e ONU", title, help, words, cmd: { olt: c } });
const F = "Localizar", A = "Alcance", P = "Porta e sinal", L = "VLAN, MAC e ARP", R = "Roteamento", H = "Logs e saúde";
export const LIBRARY: Entry[] = [
  q(F, "Achar interface pela descrição", "Lista as interfaces cuja descrição contém o texto.", "circuito cliente descricao", "show interfaces description | include {texto}", "show interfaces description | include {texto}", "display interface description | include {texto}", "show interfaces descriptions | match {texto}", "show ports description | include {texto}", '/interface print where comment~"{texto}"'),
  q(F, "Procurar texto na configuração", "Acha uma rota estática, VLAN, IP ou nome em toda a configuração.", "config running rota estatica", "show running-config | include {texto}", "show running-config | include {texto}", "display current-configuration | include {texto}", "show configuration | display set | match {texto}", "show configuration | include {texto}", 0),
  q(F, "Ver a configuração de uma interface", "Mostra só o trecho dessa interface: IP, VLAN, VRF e limites.", "config interface", "show running-config interface {porta}", "show running-config interface {porta}", "display current-configuration interface {porta}", "show configuration interfaces {porta} | display set", "show ports {porta} configuration no-refresh", '/interface print detail where name="{porta}"'),
  q(A, "Pingar a partir do equipamento", "O teste sai do equipamento, não do seu computador. Falta de resposta pode ser só bloqueio de ICMP.", "ping icmp", "ping {ip}", "ping {ip}", "ping {ip}", "ping {ip} count 5", "ping {ip}", "/ping {ip} count=5"),
  q(A, "Pingar dentro de uma VRF", "Usa a tabela da VRF. A origem deve ser um IP do próprio equipamento nela.", "ping vrf gerencia vpn", "ping vrf {vrf} {ip} source {origem}", "ping vrf {vrf} {ip} source {origem}", "ping -vpn-instance {vrf} -a {origem} {ip}", "ping routing-instance {vrf} source {origem} {ip} count 5", "ping vr {vrf} {ip}", "/ping {ip} vrf={vrf} src-address={origem} count=5"),
  q(A, "Traceroute a partir do equipamento", "Mostra salto a salto por onde o tráfego sai.", "tracert caminho", "traceroute {ip}", "traceroute {ip}", "tracert {ip}", "traceroute {ip}", "traceroute {ip}", "/tool traceroute {ip} count=3"),
  q(A, "Traceroute dentro de uma VRF", "O mesmo teste, na tabela da VRF.", "tracert vrf", "traceroute vrf {vrf} {ip}", "traceroute vrf {vrf} {ip}", "tracert -vpn-instance {vrf} {ip}", "traceroute routing-instance {vrf} {ip}", "traceroute vr {vrf} {ip}", 0),
  q(A, "Ver a rota para um IP", "Próximo salto e protocolo que ensinou a rota.", "route tabela", "show ip route {ip}", "show route {ip}", "display ip routing-table {ip}", "show route {ip}", "show iproute {ip}", "/ip route print where {ip} in dst-address"),
  q(A, "Ver a rota dentro de uma VRF", "A rota na tabela da VRF.", "route vrf", "show ip route vrf {vrf} {ip}", "show route vrf {vrf} {ip}", "display ip routing-table vpn-instance {vrf} {ip}", "show route table {vrf}.inet.0 {ip}", "show iproute {ip} vr {vrf}", 0),
  q(P, "Resumo das interfaces", "Uma linha por interface, com estado e IP.", "up down status", "show ip interface brief", "show ipv4 interface brief", "display interface brief", "show interfaces terse", "show ports no-refresh", "/interface print"),
  q(P, "Detalhes e erros da interface", "Tráfego, erros e descartes. CRC aumentando costuma ser cabo, fibra ou módulo.", "crc drops trafego erros", "show interfaces {porta}", "show interfaces {porta}", "display interface {porta}", "show interfaces {porta} extensive", "show ports {porta} rxerrors no-refresh", '/interface print stats where name="{porta}"'),
  q(P, "Sinal óptico do módulo", "Potência transmitida e recebida.", "fibra sfp optica dbm luz", "show interfaces {porta} transceiver detail", "show controllers {porta} phy", "display transceiver interface {porta} verbose", "show interfaces diagnostics optics {porta}", "show ports {porta} transceiver information detail", "/interface ethernet monitor {porta} once"),
  q(P, "Vizinhos ligados nas portas (LLDP)", "Qual equipamento está do outro lado de cada porta.", "lldp cdp vizinho", "show lldp neighbors", "show lldp neighbors", "display lldp neighbor brief", "show lldp neighbors", "show lldp neighbors", "/ip neighbor print"),
  q(L, "Portas de uma VLAN", "Onde a VLAN está configurada.", "vlan trunk", "show vlan id {vlan}", 0, "display vlan {vlan}", "show vlans {vlan}", "show vlan {vlan}", "/interface bridge vlan print where vlan-ids={vlan}"),
  q(L, "MACs aprendidos numa VLAN", "Se o MAC do cliente não aparece, o problema está antes deste equipamento.", "mac fdb", "show mac address-table vlan {vlan}", 0, "display mac-address vlan {vlan}", "show ethernet-switching table vlan-id {vlan}", "show fdb vlan {vlan}", "/interface bridge host print where vid={vlan}"),
  q(L, "Tabela ARP de um IP", "Qual MAC respondeu por esse IP.", "arp mac", "show ip arp {ip}", "show arp {ip}", "display arp | include {ip}", "show arp no-resolve | match {ip}", "show iparp {ip}", "/ip arp print where address={ip}"),
  q(L, "ARP dentro de uma VRF", "Mostra se alguém respondeu naquela VRF.", "arp vrf", "show ip arp vrf {vrf}", "show arp vrf {vrf}", "display arp vpn-instance {vrf}", "show arp vpn {vrf} no-resolve", "show iparp vr {vrf}", 0),
  q(L, "Serviços L2 (pseudowire, VPLS)", "Estado dos circuitos L2 sobre MPLS.", "xconnect vsi vpls l2vpn", "show xconnect all", "show l2vpn xconnect", "display mpls l2vc brief", "show l2circuit connections", "show l2vpn", "/interface vpls print"),
  q(R, "Vizinhos BGP", "Resumo das sessões. Um número de prefixos indica sessão estabelecida.", "bgp peer sessao", "show ip bgp summary", "show bgp summary", "display bgp peer", "show bgp summary", "show bgp neighbor", "/routing bgp session print"),
  q(R, "Vizinhos BGP de uma VRF", "Sessões com clientes de VPN.", "bgp vrf vpn", "show ip bgp vpnv4 vrf {vrf} summary", "show bgp vrf {vrf} summary", "display bgp vpnv4 vpn-instance {vrf} peer", "show bgp summary instance {vrf}", 0, 0),
  q(R, "Rotas recebidas de um vizinho", "O que o vizinho está nos ensinando.", "bgp received routes", "show ip bgp neighbors {vizinho} routes", "show bgp neighbors {vizinho} routes", "display bgp routing-table peer {vizinho} received-routes", "show route receive-protocol bgp {vizinho}", "show bgp neighbor {vizinho} received-routes all", 0),
  q(R, "Rotas anunciadas a um vizinho", "O que estamos anunciando.", "bgp advertised anuncio", "show ip bgp neighbors {vizinho} advertised-routes", "show bgp neighbors {vizinho} advertised-routes", "display bgp routing-table peer {vizinho} advertised-routes", "show route advertising-protocol bgp {vizinho}", "show bgp neighbor {vizinho} transmitted-routes all", 0),
  q(R, "Vizinhos OSPF", "Full é o normal. Preso em ExStart costuma ser MTU diferente.", "ospf adjacencia", "show ip ospf neighbor", "show ospf neighbor", "display ospf peer brief", "show ospf neighbor", "show ospf neighbor", "/routing ospf neighbor print"),
  q(R, "Vizinhos LDP", "Sessões de distribuição de rótulos MPLS.", "mpls ldp", "show mpls ldp neighbor", "show mpls ldp neighbor brief", "display mpls ldp session", "show ldp neighbor", "show mpls ldp peer", "/mpls ldp neighbor print"),
  q(H, "Procurar nos logs", "Linhas do log com o texto.", "log eventos", "show logging | include {texto}", "show logging | include {texto}", "display logbuffer | include {texto}", "show log messages | match {texto}", "show log match {texto}", '/log print where message~"{texto}"'),
  q(H, "Tempo ligado e versão", "Tempo curto indica que reiniciou há pouco.", "uptime version", "show version", "show version", "display version", "show system uptime", "show switch", "/system resource print"),
  q(H, "Últimas mudanças de configuração", "Quem mudou e quando. No IOS depende do registro de comandos estar ligado.", "commit mudanca quem", "show archive log config all", "show configuration commit list", "display configuration commit list", "show system commit", 0, "/system history print"),
  q(H, "CPU", "CPU alta causa lentidão e queda de sessões.", "cpu processador", "show processes cpu sorted", "show processes cpu", "display cpu-usage", "show chassis routing-engine", "show cpu-monitoring", "/system resource print"),
  q(H, "Memória", "Uso de memória do equipamento.", "memoria ram", "show processes memory sorted", "show memory summary", "display memory-usage", "show chassis routing-engine", "show memory", "/system resource print"),
  o("ONTs de uma PON", "Lista as ONTs da porta, com estado e última queda.", "onu lista", "display ont info summary {pon}/{ponp}"),
  o("Sinal óptico das ONTs", "Potência recebida pela ONT. Entre no modo da placa antes: interface gpon {pon}.", "onu sinal dbm", "display ont optical-info {ponp} {ont}"),
  o("Portas ethernet da ONT", "Velocidade e estado do cabo no cliente. Precisa estar no modo da placa.", "onu lan", "display ont port state {ponp} {ont} eth-port all"),
  o("Achar ONT pelo serial", "Em qual PON a ONT está cadastrada.", "onu sn", "display ont info by-sn {serial}"),
  o("ONTs esperando autorização", "Conectadas à fibra e ainda não cadastradas.", "autofind nova", "display ont autofind all"),
];
const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
export function search(text: string, v: Vendor) {
  const w = plain(text).split(/\s+/).filter(Boolean);
  return LIBRARY.filter((e) => e.cmd[v] && w.every((x) => plain(`${e.title} ${e.help} ${e.words} ${e.group} ${e.cmd[v]}`).includes(x)));
}
export const fieldsOf = (c: string) => [...new Set([...c.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))];
/** Valor com quebra de linha viraria comando: some com qualquer caractere de controle. */
export const fill = (c: string, v: Record<string, string>) => c.replace(/\{(\w+)\}/g, (_, k) => (v[k] ?? "").replace(/[\x00-\x1f\x7f]/g, "").trim());
export function detectVendor(line: string, text: string): Vendor | null {
  const l = line.trim();
  if (/^MA5[68]\d\d[\w-]*(\(.*\))?[>#]/.test(l) || /SmartAX MA5/i.test(text)) return "olt";
  if (/^RP\/\d+\//.test(l)) return "xr";
  if (/^<[\w.-]+>/.test(l) || /^\[[~*]?[\w.-]+\]/.test(l)) return "vrp";
  if (/^\[[^@\s]+@[^\]]+\] ?.*>/.test(l) || /MikroTik/i.test(text)) return "ros";
  if (/^(\* )?[\w-]+\.\d+ [#>]/.test(l) || /ExtremeXOS/i.test(text)) return "exos";
  if (/^[\w.-]+@[\w.-]+>/.test(l) || /JUNOS/.test(text)) return "junos";
  if (/^[\w.-]+(\([\w-]+\))?[>#]/.test(l)) return "ios";
  return null;
}
/** Tira a paginação e mostra a configuração inteira. */
export const BACKUP: Record<Vendor, string[]> = { ios: ["terminal length 0", "show running-config"], xr: ["terminal length 0", "show running-config"], vrp: ["screen-length 0 temporary", "display current-configuration"], junos: ["show configuration | display set | no-more"], exos: ["disable clipaging", "show configuration"], ros: ["/export"], olt: ["display current-configuration"] };
