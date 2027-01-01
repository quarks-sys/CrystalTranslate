// Uses the pages of the running program through its debugging port. Started by run.py.
import { mkdirSync, readFileSync, rmdirSync } from "node:fs";

const [port, data] = process.argv.slice(2);
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const say = (ok, name, extra = "") => console.log(`${ok ? "ok   " : "FAIL "} ${name} ${extra}`);

async function connect(path) {
  for (let i = 0; i < 60; i++) {
    const pages = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).catch(() => []);
    const page = pages.find((p) => p.type === "page" && new URL(p.url).pathname === path);
    if (page) {
      const socket = new WebSocket(page.webSocketDebuggerUrl);
      await new Promise((done) => (socket.onopen = done));
      const waiting = new Map();
      let id = 0;
      socket.onmessage = ({ data }) => {
        const message = JSON.parse(data);
        waiting.get(message.id)?.(message.result);
      };
      return (expression) =>
        new Promise((done) => {
          waiting.set(++id, (r) => done(r?.result?.value));
          const params = { expression, awaitPromise: true, returnByValue: true };
          socket.send(JSON.stringify({ id, method: "Runtime.evaluate", params }));
        });
    }
    await sleep(100);
  }
  throw new Error(`no page ${path}`);
}

async function until(run, expression, ms = 5000) {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(40)) if (await run(`!!(${expression})`)) return true;
  return false;
}

const button = (text) => `[...document.querySelectorAll("button")].find((b) => b.innerText.trim().startsWith(${JSON.stringify(text)}))`;
const click = (run, text) => run(`${button(text)}.click()`);
const shows = (text) => `document.body.innerText.includes(${JSON.stringify(text)})`;
const toast = (text) => `[...document.querySelectorAll(".crystal-popover")].some((t) => t.innerText.includes(${JSON.stringify(text)}))`;
const field = `document.querySelector('input[placeholder="deepseek-chat / gpt-4o-mini"]')`;
const type = (run, letter) =>
  run(`{ const f = ${field};
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(f, f.value + "${letter}");
    f.dispatchEvent(new Event("input", { bubbles: true })) }`);

const main = await connect("/index.html").catch(() => connect("/"));
await until(main, button("高级设置"));
await click(main, "高级设置");
await until(main, button("翻译历史"));
await click(main, "翻译历史");
say(await until(main, `document.querySelectorAll(".setting-row").length >= 300`), "the history shows every entry that is kept");

await click(main, "引擎与模型");
// The tab, not the list above it that also names the AI models
const tab = `[...document.querySelectorAll("button")].find((b) => b.innerText.trim() === "AI 模型")`;
await until(main, tab);
await main(`${tab}.click()`);
if (!(await until(main, field))) throw new Error("the field for the model is missing");
// The pauses are just around the moment when a change is saved and comes back
const typed = "abcdefghijklmnopqrstuvwxyz0123456789";
const before = await main(`${field}.value`);
let message = false;
for (const [i, letter] of [...typed].entries()) {
  await type(main, letter);
  await sleep(178 + (i % 18) * 2);
  message ||= await main(toast("划词翻译已开启"));
}
await sleep(600);
const after = await main(`${field}.value`);
say(after === before + typed, "typing while settings are saved loses no letter", after);
say(JSON.parse(readFileSync(`${data}/config.json`, "utf8")).engines.openai.model === after, "the file holds the same");
say(!message, "changing a setting does not say that translating was switched on");

mkdirSync(`${data}/config.json.tmp`); // the file cannot be written now
await type(main, "!");
say(await until(main, shows("设置没有保存成功")), "a failed save is reported");
rmdirSync(`${data}/config.json.tmp`);
await type(main, "?");
await sleep(500);

const show = (text) => main(`window.__TAURI_INTERNALS__.invoke("show_demo_popup", { text: ${JSON.stringify(text)} })`);
await show("第一句话");
const card = await connect("/popup.html");
const replace = `${button("替换原句")}?.disabled`;
say(await until(card, `${replace} === false`, 8000), "the card shows a translation");
await show("第二句话");
await until(card, shows("第二句话"));
say((await card(replace)) === true, "a new text cannot be replaced with the previous translation");
say(await until(card, `${replace} === false`, 8000), "and then its own translation arrives");
await main(`window.__TAURI_INTERNALS__.invoke("hide_popup_window")`);
process.exit();
