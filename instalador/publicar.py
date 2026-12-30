#!/usr/bin/env python3
"""Prepara a pasta downloads/ de uma versão: instalador, zip portátil, SHA256SUMS.txt e versao.json.
Rode depois de compilar e de gerar o instalador. As novidades vêm do CHANGELOG.md."""
import hashlib, json, pathlib, re, shutil, zipfile
R = pathlib.Path(__file__).resolve().parent.parent
D = R / "downloads"; D.mkdir(exist_ok=True)
W = R / "target-win/x86_64-pc-windows-gnu/release"
version = json.loads((R / "src-tauri/tauri.conf.json").read_text())["version"]
m = re.search(rf"^## {re.escape(version)} \(([^)]*)\)\n(.*?)(?=^## |\Z)", (R / "CHANGELOG.md").read_text(), re.M | re.S)
assert m, f"falta a versão {version} no CHANGELOG.md"
exe, zipf = D / "TFT-SSH-Client-Instalador.exe", D / "TFT-SSH-Client-portatil.zip"
shutil.copyfile(R / "instalador" / exe.name, exe)
with zipfile.ZipFile(zipf, "w", zipfile.ZIP_DEFLATED) as z:
    for src, name in ((W / "sonda.exe", "tft-ssh-client.exe"), (W / "WebView2Loader.dll", "WebView2Loader.dll"), (R / "LICENCAS.txt", "LICENCAS.txt")):
        z.write(src, f"TFT SSH Client/{name}")
info = lambda p: {"arquivo": p.name, "sha256": hashlib.sha256(p.read_bytes()).hexdigest(), "bytes": p.stat().st_size}
data = {"versao": version, "data": m[1], "novidades": re.findall(r"^- (.+)$", m[2], re.M), "instalador": info(exe), "portatil": info(zipf)}
(D / "versao.json").write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
(D / "SHA256SUMS.txt").write_text("".join(f"{data[k]['sha256']}  {data[k]['arquivo']}\n" for k in ("instalador", "portatil")))
print(json.dumps(data, ensure_ascii=False, indent=2))
