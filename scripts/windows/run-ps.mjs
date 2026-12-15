#!/usr/bin/env node
/**
 * Cross-platform npm script wrapper for PID2HMI Windows local test signing.
 *
 * - On non-Windows (Linux/macOS): exits cleanly with an informative message
 *   without touching Windows stores or tools, leaving standard builds intact.
 * - On Windows: invokes Windows PowerShell 5.1 with -NoProfile and
 *   process-scoped -ExecutionPolicy Bypass (never changing machine policy),
 *   preserving paths with spaces/Unicode and exact child exit codes.
 */

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const [scriptName, ...extraArgs] = process.argv.slice(2);

const ALLOWED_SCRIPTS = new Set([
  "Initialize-LocalSigning.ps1",
  "Build-LocalSigned.ps1",
  "Test-LocalSignatures.ps1",
  "Remove-LocalSigning.ps1",
]);

if (!scriptName) {
  console.error(
    "[PID2HMI] Uso interno: node scripts/windows/run-ps.mjs <Script.ps1> [args...]"
  );
  process.exit(1);
}

if (!ALLOWED_SCRIPTS.has(scriptName)) {
  console.error(
    `[PID2HMI] Script PowerShell nao permitido: ${scriptName}. Permitidos: ${Array.from(ALLOWED_SCRIPTS).join(", ")}`
  );
  process.exit(1);
}

if (process.platform !== "win32") {
  console.error(
    `[PID2HMI] O comando de assinatura Authenticode local (${scriptName}) e exclusivo para Windows.`
  );
  console.error(
    "[PID2HMI] Em Linux/macOS, utilize os comandos normais de build (ex.: npm run build / npx tauri build)."
  );
  process.exit(1);
}

const scriptPath = path.join(__dirname, scriptName);
if (!fs.existsSync(scriptPath)) {
  console.error(`[PID2HMI] Script PowerShell nao encontrado: ${scriptPath}`);
  process.exit(1);
}

const systemRoot = process.env.SystemRoot || "C:\\Windows";
const winPs51 = path.join(
  systemRoot,
  "System32",
  "WindowsPowerShell",
  "v1.0",
  "powershell.exe"
);
const psExe = fs.existsSync(winPs51) ? winPs51 : "powershell.exe";

const result = spawnSync(
  psExe,
  ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", scriptPath, ...extraArgs],
  {
    stdio: "inherit",
    windowsHide: false,
  }
);

if (result.error) {
  console.error(
    `[PID2HMI] Falha ao iniciar PowerShell (${psExe}): ${result.error.message}`
  );
  process.exit(1);
}

process.exit(typeof result.status === "number" ? result.status : 1);
