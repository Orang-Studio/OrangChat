import { cpSync } from "node:fs";
process.chdir(`${import.meta.dirname}/..`);
cpSync("assets", "build", { recursive: true });
cpSync("src/picker.html", "dist/picker.html");
cpSync("../../packages/shared/games.json", "dist/games.json");
