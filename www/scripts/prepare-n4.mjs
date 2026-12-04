import { mkdir, readFile, writeFile } from "node:fs/promises";

const guide = await readFile(
  new URL("../../n4/llms.txt", import.meta.url),
  "utf8"
);
const body = guide.replace(/^# [^\r\n]+\r?\n(?:\r?\n)*/, "");
if (body === guide) throw new Error("Expected an H1 in the N4 authoring guide");

const directory = new URL("../content/docs/n4/", import.meta.url);
await mkdir(directory, { recursive: true });
await writeFile(
  new URL("index.md", directory),
  `---
title: N4 film authoring
description: Create, validate, review, and export an editable N4 film.
---

${body}`
);
