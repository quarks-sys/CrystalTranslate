/**
 * Static UI check for the interface rules in CLAUDE.md
 * Checks:
 * 1. Zero font-black (900) usage across src/
 * 2. Zero colored system Emoji in non-comment UI source
 * 3. Zero hardcoded light background/dark text classes on index.html <body>
 * 4. Zero native <select> elements in React components
 */
import fs from "fs";
import path from "path";

const root = process.cwd();
const srcDir = path.join(root, "src");

function walk(dir) {
  let out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out = out.concat(walk(full));
    else if (/\.(tsx?|css)$/.test(entry.name)) out.push(full);
  }
  return out;
}

const files = walk(srcDir);
const emojiRegex = /[\u{1F300}-\u{1FAFF}\u{2600}-\u{27BF}]/gu;

let violations = [];

for (const file of files) {
  const raw = fs.readFileSync(file, "utf8");
  const rel = path.relative(root, file);

  // Strip block & line comments for Emoji check
  const noComments = raw.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/.*/g, "");

  if (/\bfont-black\b|font-weight\s*:\s*900\b/.test(noComments)) {
    violations.push(`[font-black] ${rel}`);
  }

  const emojis = noComments.match(emojiRegex);
  if (emojis && emojis.length > 0) {
    violations.push(`[emoji] ${rel}: ${[...new Set(emojis)].join(" ")}`);
  }

  if (/\.tsx$/.test(file) && /<select\b/i.test(noComments)) {
    violations.push(`[native-select] ${rel}`);
  }
}

const indexHtml = fs.readFileSync(path.join(root, "index.html"), "utf8");
if (/<body[^>]*class=/i.test(indexHtml)) {
  violations.push("[index.html] <body> must not hardcode theme/color classes");
}

if (violations.length === 0) {
  console.log("CRYSTAL_UI_SPEC_AUDIT_PASS: 0 font-black, 0 UI Emoji, 0 native <select>, 0 body color hardcodes.");
  process.exit(0);
} else {
  console.error("CRYSTAL_UI_SPEC_AUDIT_FAIL:");
  for (const v of violations) console.error(" - " + v);
  process.exit(1);
}
