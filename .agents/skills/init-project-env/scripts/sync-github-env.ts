#!/usr/bin/env bun

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";

interface Ruleset {
  name: string;
  rules?: Array<{
    type?: string;
    parameters?: {
      allowed_merge_methods?: string[];
    };
  }>;
}

interface RepoMetadata {
  full_name: string;
  allow_auto_merge: boolean;
  delete_branch_on_merge: boolean;
  allow_squash_merge: boolean;
  allow_merge_commit: boolean;
  allow_rebase_merge: boolean;
}

interface RulesetSummary {
  id: number;
  name: string;
}

function printUsage(): void {
  console.log(`Usage: sync-github-env.ts [--dry-run] [--help]

Sync GitHub repository PR settings and branch ruleset from .github/ruleset.json,
check gh event availability, and verify Secrets referenced in .github/workflows/*.yml.

Options:
  --dry-run   Show planned changes without modifying GitHub repository state
  -h, --help  Show this help message`);
}

function parseArgs(argv: string[]): { dryRun: boolean } {
  let dryRun = false;
  for (const arg of argv) {
    if (arg === "--dry-run") {
      dryRun = true;
    } else if (arg === "-h" || arg === "--help") {
      printUsage();
      process.exit(0);
    } else {
      console.error(`[error] Unknown option: ${arg}`);
      printUsage();
      process.exit(2);
    }
  }
  return { dryRun };
}

async function run(
  cmd: string[],
  options?: { input?: string; allowFailure?: boolean },
): Promise<{ ok: boolean; stdout: string; stderr: string }> {
  const proc = Bun.spawn(cmd, {
    stdin: options?.input !== undefined ? new TextEncoder().encode(options.input) : "ignore",
    stdout: "pipe",
    stderr: "pipe",
  });

  const [stdout, stderr, exitCode] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
    proc.exited,
  ]);

  const ok = exitCode === 0;
  if (!ok && !options?.allowFailure) {
    const detail = stderr.trim() || stdout.trim();
    throw new Error(detail || `${cmd.join(" ")} exited with ${exitCode}`);
  }

  return { ok, stdout: stdout.trim(), stderr: stderr.trim() };
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function collectDrifts(expected: unknown, actual: unknown, path = ""): string[] {
  if (Array.isArray(expected)) {
    if (!Array.isArray(actual)) {
      return [path || "root"];
    }
    if (expected.length !== actual.length) {
      return [`${path || "root"} (length ${actual.length} -> ${expected.length})`];
    }
    return expected.flatMap((item, index) => collectDrifts(item, actual[index], `${path}[${index}]`));
  }

  if (isPlainObject(expected)) {
    if (!isPlainObject(actual)) {
      return [path || "root"];
    }
    return Object.entries(expected).flatMap(([key, value]) => {
      const nextPath = path ? `${path}.${key}` : key;
      if (!(key in actual)) {
        return [`${nextPath} (missing)`];
      }
      return collectDrifts(value, actual[key], nextPath);
    });
  }

  if (expected !== actual) {
    return [`${path || "root"} (${JSON.stringify(actual)} -> ${JSON.stringify(expected)})`];
  }
  return [];
}

function deriveDesiredSettings(ruleset: Ruleset): Omit<RepoMetadata, "full_name"> {
  const prRule = ruleset.rules?.find((rule) => rule.type === "pull_request");
  const methods = prRule?.parameters?.allowed_merge_methods;
  const effective = methods && methods.length > 0 ? methods : ["squash"];

  return {
    allow_auto_merge: true,
    delete_branch_on_merge: true,
    allow_squash_merge: effective.includes("squash"),
    allow_merge_commit: effective.includes("merge"),
    allow_rebase_merge: effective.includes("rebase"),
  };
}

function collectReferencedSecrets(workflowsDir: string): string[] {
  if (!existsSync(workflowsDir)) {
    return [];
  }

  const secretNames = new Set<string>();
  for (const entry of readdirSync(workflowsDir, { withFileTypes: true })) {
    if (!entry.isFile() || (!entry.name.endsWith(".yml") && !entry.name.endsWith(".yaml"))) {
      continue;
    }
    const content = readFileSync(join(workflowsDir, entry.name), "utf8");
    for (const match of content.matchAll(/\bsecrets\.([A-Za-z0-9_]+)\b/g)) {
      if (match[1] && match[1] !== "GITHUB_TOKEN") {
        secretNames.add(match[1]);
      }
    }
  }
  return [...secretNames].sort();
}

async function syncRepoSettings(
  repo: string,
  ruleset: Ruleset,
  currentRepo: RepoMetadata,
  dryRun: boolean,
): Promise<void> {
  const desired = deriveDesiredSettings(ruleset);
  const drifts = collectDrifts(desired, currentRepo);
  const summary = Object.entries(desired)
    .map(([key, value]) => `${key}=${value}`)
    .join(", ");

  if (drifts.length === 0) {
    console.log(`[ok] Repo PR settings: ${summary}`);
  } else if (dryRun) {
    console.log(`[dry-run] Would update repo PR settings: ${drifts.join(", ")}`);
  } else {
    await run(["gh", "api", "--method", "PATCH", `repos/${repo}`, "--input", "-"], {
      input: JSON.stringify(desired),
    });
    console.log(`[updated] Repo PR settings: ${summary}`);
  }
}

async function syncRuleset(
  repo: string,
  rulesetPath: string,
  ruleset: Ruleset,
  existingRulesets: RulesetSummary[],
  dryRun: boolean,
): Promise<void> {
  const existing = existingRulesets.find((item) => item.name === ruleset.name);
  if (!existing) {
    if (dryRun) {
      console.log(`[dry-run] Would create ruleset '${ruleset.name}' from .github/ruleset.json`);
      return;
    }
    const created = JSON.parse(
      (await run(["gh", "api", "--method", "POST", `repos/${repo}/rulesets`, "--input", rulesetPath])).stdout,
    ) as { id: number };
    console.log(`[created] Ruleset '${ruleset.name}' (id: ${created.id}) created`);
    return;
  }

  const remoteRuleset = JSON.parse(
    (await run(["gh", "api", `repos/${repo}/rulesets/${existing.id}`])).stdout,
  ) as unknown;
  const drifts = collectDrifts(ruleset, remoteRuleset);

  if (drifts.length === 0) {
    console.log(`[ok] Ruleset '${ruleset.name}' (id: ${existing.id}) already matches .github/ruleset.json`);
  } else if (dryRun) {
    console.log(
      `[dry-run] Would update ruleset '${ruleset.name}' (id: ${existing.id}) from .github/ruleset.json: ${drifts.join(", ")}`,
    );
  } else {
    await run(["gh", "api", "--method", "PUT", `repos/${repo}/rulesets/${existing.id}`, "--input", rulesetPath]);
    console.log(`[updated] Ruleset '${ruleset.name}' (id: ${existing.id}) synced`);
  }
}

async function reportSecrets(
  referencedSecrets: string[],
  repoSecretsRes: { ok: boolean; stdout: string },
  orgSecretsRes: { ok: boolean; stdout: string },
): Promise<void> {
  if (referencedSecrets.length === 0) {
    return;
  }
  if (!repoSecretsRes.ok) {
    console.log("[info] Skipped workflow secrets check (cannot query repository secrets)");
    return;
  }

  const available = new Set(
    [repoSecretsRes.stdout, orgSecretsRes.ok ? orgSecretsRes.stdout : ""]
      .join("\n")
      .split(/\r?\n/)
      .filter(Boolean),
  );
  const missing = referencedSecrets.filter((name) => !available.has(name));

  if (missing.length === 0) {
    console.log("[ok] All workflow secrets are present");
  } else {
    console.log(`[warn] Missing workflow secrets (verify in GitHub Repo/Org Settings): ${missing.join(" ")}`);
  }
}

function reportEventAccess(eventRes: { ok: boolean; stdout: string; stderr: string }): void {
  if (!eventRes.ok) {
    const detail = eventRes.stderr || eventRes.stdout || "unavailable";
    console.log(`[warn] gh event subscriptions unavailable (${detail})`);
    return;
  }

  const subscriptions = JSON.parse(eventRes.stdout) as Array<{ id: string }>;
  console.log(`[ok] gh event subscriptions: available (${subscriptions.length} active)`);
}

async function main(): Promise<void> {
  const { dryRun } = parseArgs(process.argv.slice(2));

  for (const cmd of ["git", "gh"]) {
    if (!Bun.which(cmd)) {
      console.error(`[error] Missing required command: ${cmd}`);
      process.exit(1);
    }
  }

  if (!(await run(["gh", "auth", "token"], { allowFailure: true })).ok) {
    console.error("[error] GitHub CLI active account is not authenticated. Run: gh auth login");
    process.exit(1);
  }

  const repoRoot = (await run(["git", "rev-parse", "--show-toplevel"])).stdout;
  const rulesetPath = join(repoRoot, ".github", "ruleset.json");
  if (!existsSync(rulesetPath)) {
    console.error(`[error] Ruleset file not found: ${rulesetPath}`);
    process.exit(1);
  }

  const ruleset = JSON.parse(readFileSync(rulesetPath, "utf8")) as Ruleset;
  if (!ruleset.name) {
    console.error(`[error] Missing 'name' field in ${rulesetPath}`);
    process.exit(1);
  }

  const referencedSecrets = collectReferencedSecrets(join(repoRoot, ".github", "workflows"));
  const skipSecrets = Promise.resolve({ ok: false, stdout: "", stderr: "" });

  const [repoRes, rulesetsRes, repoSecretsRes, orgSecretsRes, eventRes] = await Promise.all([
    run(["gh", "api", "repos/{owner}/{repo}"]),
    run(["gh", "api", "repos/{owner}/{repo}/rulesets"]),
    referencedSecrets.length > 0
      ? run(["gh", "api", "repos/{owner}/{repo}/actions/secrets", "--paginate", "--jq", ".secrets[].name"], {
          allowFailure: true,
        })
      : skipSecrets,
    referencedSecrets.length > 0
      ? run(
          ["gh", "api", "repos/{owner}/{repo}/actions/organization-secrets", "--paginate", "--jq", ".secrets[].name"],
          { allowFailure: true },
        )
      : skipSecrets,
    run(["gh", "event", "subscription", "list", "--json", "id"], { allowFailure: true }),
  ]);

  const currentRepo = JSON.parse(repoRes.stdout) as RepoMetadata;
  const existingRulesets = JSON.parse(rulesetsRes.stdout) as RulesetSummary[];
  const repo = currentRepo.full_name;

  console.log(`[info] Target repository: ${repo}`);

  await syncRepoSettings(repo, ruleset, currentRepo, dryRun);
  await syncRuleset(repo, rulesetPath, ruleset, existingRulesets, dryRun);
  reportEventAccess(eventRes);
  await reportSecrets(referencedSecrets, repoSecretsRes, orgSecretsRes);
}

main().catch((error: unknown) => {
  const message = error instanceof Error ? error.message : String(error);
  console.error(`[error] ${message}`);
  process.exit(1);
});
