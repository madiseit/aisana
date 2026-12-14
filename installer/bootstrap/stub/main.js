// T59.2: the stand-in page of the installer window (see index.html).
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
let done = false;
invoke("setup_info").then((info) => {
  $("title").textContent = "Aisana " + info.version;
  $("note").textContent = info.mode === "update" ? "Update from " + (info.installedVersion || "?") + " · " + info.lang : "Install · " + info.lang;
  $("install").textContent = info.mode === "update" ? "Update" : "Install";
});
listen("setup_progress", (e) => { $("bar").style.width = e.payload.pct + "%"; $("note").textContent = e.payload.pct + "%"; });
listen("setup_done", (e) => {
  const install = $("install");
  install.disabled = false;
  if (e.payload.ok) { done = true; install.textContent = "Launch"; $("note").textContent = "100%"; }
  else { install.textContent = "Retry"; $("note").textContent = e.payload.error; $("log").hidden = false; }
});
$("install").onclick = () => {
  if (done) { invoke("setup_launch"); return; }
  $("install").disabled = true; $("log").hidden = true; $("bar").style.width = "0";
  invoke("setup_start").catch((err) => { $("note").textContent = String(err); });
};
$("log").onclick = () => invoke("setup_open_log");
$("close").onclick = () => invoke("setup_close");
