import { existsSync } from "node:fs";
import { defineConfig, env } from "prisma/config";
for (const path of [".env", "packages/server-rs/.env"]) {if (existsSync(path)) process.loadEnvFile(path);}
export default defineConfig({schema: "prisma/schema.prisma", migrations: { path: "prisma/migrations" }, datasource: { url: env("DATABASE_URL") },});