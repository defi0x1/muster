// First-run setup. Only this local page can call the app (capabilities/setup.json).
const invoke = window.__TAURI__.core.invoke;
const $ = (id) => document.getElementById(id);
let data = "";
let folder = null;
let waiting = false;

function draw(s) {
  if (s.port) {
    location.href = `http://127.0.0.1:${s.port}/`;
    return;
  }
  const busy = s.starting || waiting;
  $("busy").hidden = !busy;
  $("form").hidden = busy;
  if (!data) data = s.data;
  if (folder === null && s.worker_folder) folder = s.worker_folder;
  $("data").textContent = data;
  $("folder").textContent = folder || "None";
  $("clear-folder").hidden = !folder;
  $("errors").hidden = busy || s.errors.length === 0;
  $("lines").replaceChildren(...s.errors.map((l) => {
    const li = document.createElement("li");
    li.textContent = l;
    return li;
  }));
}

async function poll() {
  try {
    const s = await invoke("status");
    if (!s.starting) waiting = false;
    draw(s);
  } finally {
    setTimeout(poll, 800);
  }
}

$("pick-data").onclick = async () => {
  const p = await invoke("choose_folder", { prompt: "Muster data folder" });
  if (p) { data = p; $("data").textContent = p; }
};
$("pick-folder").onclick = async () => {
  const p = await invoke("choose_folder", { prompt: "Folder for a local worker (a Git repository)" });
  if (p) { folder = p; $("folder").textContent = p; $("clear-folder").hidden = false; }
};
$("clear-folder").onclick = () => { folder = ""; $("folder").textContent = "None"; $("clear-folder").hidden = true; };
$("start").onclick = async () => {
  waiting = true;
  await invoke("start", { data, workerFolder: folder || null });
};
poll();
