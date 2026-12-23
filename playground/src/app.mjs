import { samples } from "./samples.mjs";
import { MAX_BYTES } from "./operations.mjs";

const $ = (id) => document.getElementById(id);
const input = $("input"), output = $("output"), xsd = $("xsd");
let mode = "convert", direction = "xml", worker, ready = false;
let request = 0, timer, deadline, pending = false, lastOutput = "";
const encoder = new TextEncoder();
const drafts = { xml: samples.mixed.xml, json: "", xsd: samples.mixed.xsd };
function highlight(text, language) {
  const fragment = document.createDocumentFragment();
  const token = (value, kind) => {
    const span = document.createElement("span");
    span.className = `syntax-${kind}`;
    span.textContent = value;
    fragment.append(span);
  };
  let end = 0;
  if (language === "json") {
    const pattern = /"(?:\\.|[^"\\])*"\s*:|"(?:\\.|[^"\\])*"|\b(?:true|false|null|-?\d+(?:\.\d+)?)\b/g;
    for (const match of text.matchAll(pattern)) {
      fragment.append(document.createTextNode(text.slice(end, match.index)));
      token(match[0], match[0].endsWith(":") ? "key" : match[0].startsWith('"') ? "string" : "number");
      end = match.index + match[0].length;
    }
  } else {
    let start;
    while ((start = text.indexOf("<", end)) !== -1) {
      const comment = text.startsWith("<!--", start);
      const close = text.indexOf(comment ? "-->" : ">", start + 1);
      if (close === -1) break;
      fragment.append(document.createTextNode(text.slice(end, start)));
      end = close + (comment ? 3 : 1);
      token(text.slice(start, end), comment ? "comment" : "tag");
    }
  }
  fragment.append(document.createTextNode(text.slice(end) + "\n"));
  return fragment;
}

function paint(id) {
  const el = $(id);
  const language = id === "input" ? (mode === "convert" && direction === "json" ? "json" : "xml")
    : (mode === "convert" && direction === "json" ? "xml" : "json");
  // Avoid expensive highlighting for large documents while keeping them editable.
  if (el.value.length < 100000) $(id + "-highlight").replaceChildren(highlight(el.value, language));
  else $(id + "-highlight").textContent = el.value + "\n";
  $(id + "-lines").textContent = Array.from({ length: Math.min(el.value.split("\n").length, 10000) }, (_, i) => i + 1).join("\n");
  $(id + "-size").textContent = `${encoder.encode(el.value).length.toLocaleString()} B`;
  syncScroll(id);
}

function syncScroll(id) {
  $(id + "-highlight").scrollTop = $(id).scrollTop;
  $(id + "-highlight").scrollLeft = $(id).scrollLeft;
  $(id + "-lines").scrollTop = $(id).scrollTop;
}

function status(text, state = "") {
  $("status").textContent = text;
  $("status").parentElement.className = `run-status ${state}`;
}

function clearResult() {
  output.value = "";
  lastOutput = "";
  $("copy").disabled = $("download").disabled = true;
  $("error").hidden = true;
  paint("output");
}

function invalidate() {
  request++;
  clearTimeout(timer);
  clearResult();
  if (pending) {
    clearTimeout(deadline);
    // Synchronous Wasm work is cancelled by replacing its worker.
    startWorker();
  }
  status(ready ? "Ready when you are." : "Loading the XML engine…");
}

function startWorker() {
  worker?.terminate();
  ready = false;
  pending = false;
  $("run").disabled = true;
  const current = new Worker(new URL("./worker.mjs", import.meta.url), { type: "module" });
  worker = current;
  const fail = (message) => {
    clearTimeout(deadline);
    ready = false;
    pending = false;
    current.terminate();
    status("The engine could not load.", "failure");
    $("error").textContent = `${message}\nReload the page to try again. You can also use the library or CLI.`;
    $("error").hidden = false;
    $("run").disabled = true;
  };
  deadline = setTimeout(() => fail("Loading timed out. Check your connection."), 30000);
  current.onerror = () => fail("WebAssembly is unavailable or a required file could not load.");
  current.onmessage = ({ data }) => {
    if (current !== worker) return;
    if (data.type === "ready") {
      clearTimeout(deadline);
      ready = true;
      $("run").disabled = false;
      status($("error").hidden ? "Engine ready." : "Ready. Auto-run is paused.", $("error").hidden ? "success" : "failure");
      if ($("auto").checked) run();
      return;
    }
    if (data.type === "load-error") return fail(data.error);
    if (data.id !== request) return;
    pending = false;
    clearTimeout(deadline);
    $("run").disabled = false;
    if (data.error) {
      clearResult();
      $("error").textContent = data.error;
      $("error").hidden = false;
      status(mode === "validate" ? "Validation failed. Check the document and schema." : "Check your input below.", "failure");
      return;
    }
    output.value = data.output;
    lastOutput = data.output;
    paint("output");
    $("copy").disabled = $("download").disabled = false;
    const action = mode === "validate" ? "Valid XML" : mode === "schema" ? "Schema generated" : "Converted";
    status(`${action} · ${data.elapsed < 1 ? "< 1" : data.elapsed.toFixed(1)} ms`, "success");
  };
}

function run() {
  clearTimeout(timer);
  if (!ready || pending) return;
  clearResult();
  if (encoder.encode(input.value).length + (mode === "validate" ? encoder.encode(xsd.value).length : 0) > MAX_BYTES) {
    status("Input exceeds the 2 MB playground limit.", "failure");
    $("error").textContent = "Use the library or CLI for larger documents.";
    $("error").hidden = false;
    return;
  }
  pending = true;
  $("run").disabled = true;
  status("Working locally…");
  const id = ++request;
  worker.postMessage({ id, mode, direction, input: input.value, xsd: mode === "validate" ? xsd.value : "" });
  deadline = setTimeout(() => {
    if (id !== request) return;
    $("auto").checked = false;
    startWorker();
    status("Stopped after 8 seconds. Auto-run is paused.", "failure");
    $("error").textContent = "This document took too long for the playground. Try a smaller input, or use the library or CLI.";
    $("error").hidden = false;
  }, 8000);
}

function schedule() {
  if ($("auto").checked) timer = setTimeout(run, 400);
}

function saveDraft() {
  drafts[mode === "schema" ? "xsd" : mode === "convert" ? direction : "xml"] = input.value;
  if (mode === "validate") drafts.xsd = xsd.value;
}

function configure() {
  document.querySelectorAll(".mode").forEach((button) => {
    button.classList.toggle("active", button.dataset.mode === mode);
    button.setAttribute("aria-pressed", String(button.dataset.mode === mode));
  });
  $("swap").hidden = mode !== "convert";
  $("xsd-panel").hidden = mode !== "validate";
  const jsonInput = mode === "convert" && direction === "json";
  $("input-label").textContent = mode === "schema" ? "XSD schema" : jsonInput ? "Ordered JSON" : "XML";
  $("input-file").textContent = mode === "schema" ? "schema.xsd" : jsonInput ? "document.json" : "document.xml";
  $("output-label").textContent = mode === "schema" ? "JSON Schema" : jsonInput ? "XML" : "Ordered JSON";
  $("output-file").textContent = mode === "schema" ? "schema.json" : jsonInput ? "document.xml" : "document.json";
  $("run").innerHTML = `${mode === "schema" ? "Generate schema" : mode === "validate" ? "Validate XML" : jsonInput ? "Convert to XML" : "Convert to JSON"} <span aria-hidden="true">↗</span>`;
  $("input-hint").textContent = mode === "schema" ? "Generate a Draft 2020-12 JSON Schema." : jsonInput ? "Edit the tree, then convert it back to XML." : "Text and elements share one ordered array.";
  $("output-hint").textContent = mode === "schema" ? "Shape guidance. Validate XML for full XSD checks." : mode === "validate" ? "The validated document, as an ordered tree." : "Strings stay strings. Order stays intact.";
  input.value = drafts[mode === "schema" ? "xsd" : jsonInput ? "json" : "xml"];
  xsd.value = drafts.xsd;
  input.scrollTop = input.scrollLeft = 0;
  paint("input");
}

document.querySelectorAll(".mode").forEach((button) => button.addEventListener("click", () => {
  if (mode === button.dataset.mode) return;
  saveDraft();
  invalidate();
  mode = button.dataset.mode;
  configure();
  schedule();
}));

$("swap").addEventListener("click", () => {
  saveDraft();
  const result = lastOutput;
  invalidate();
  direction = direction === "xml" ? "json" : "xml";
  if (result) drafts[direction] = result;
  configure();
  schedule();
});

$("sample").addEventListener("change", () => {
  invalidate();
  const sample = samples[$("sample").value];
  drafts.xml = sample.xml;
  drafts.xsd = sample.xsd;
  drafts.json = "";
  direction = "xml";
  configure();
  schedule();
});

for (const id of ["input", "output"]) {
  $(id).addEventListener("scroll", () => syncScroll(id));
}
input.addEventListener("input", () => {
  invalidate();
  paint("input");
  schedule();
});
xsd.addEventListener("input", () => { invalidate(); schedule(); });
$("auto").addEventListener("change", () => {
  clearTimeout(timer);
  if ($("auto").checked) run();
});
$("run").addEventListener("click", run);
document.addEventListener("keydown", (event) => {
  if ((event.metaKey || event.ctrlKey) && event.key === "Enter") { event.preventDefault(); run(); }
});
$("copy").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(lastOutput);
    status("Output copied.", "success");
  } catch {
    output.focus();
    output.select();
    status("Output selected. Press ⌘/Ctrl+C to copy.");
  }
});
$("download").addEventListener("click", () => {
  const xml = mode === "convert" && direction === "json";
  const url = URL.createObjectURL(new Blob([lastOutput], { type: xml ? "application/xml" : "application/json" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = $("output-file").textContent;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  status("Output downloaded.", "success");
});

configure();
clearResult();
startWorker();
