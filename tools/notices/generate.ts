// Writes THIRD_PARTY_NOTICES.md: the license of every Rust crate the app
// links (normal dependencies of the burnkit crate, on every platform) and
// every npm package its frontend bundle includes (the production
// dependencies in package.json and theirs), with the license texts the
// packages ship. Run with `bun run notices`; pass --check to verify that
// the committed file is current.
import { readdirSync, readFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";

const root = new URL("../..", import.meta.url).pathname;
const output = join(root, "THIRD_PARTY_NOTICES.md");

type Package = {
    name: string;
    version: string;
    license: string;
    source: string;
    texts: string[];
};

const licenseFile = /^(licen[cs]e|copying|notice)/i;

function licenseTexts(directory: string): string[] {
    if (!existsSync(directory)) return [];
    return readdirSync(directory, { withFileTypes: true })
        .filter((entry) => licenseFile.test(entry.name))
        .sort((a, b) => a.name.localeCompare(b.name))
        .flatMap((entry) => {
            const path = join(directory, entry.name);
            // A LICENSES folder holds one file per license.
            return entry.isDirectory()
                ? readdirSync(path)
                      .sort()
                      .map((file) => join(path, file))
                : [path];
        })
        .map((path) => readFileSync(path, "utf8"))
        .map((text) => text.replace(/\r\n/g, "\n").trim())
        .filter((text) => text.length > 0);
}

type CargoMetadata = {
    packages: {
        id: string;
        name: string;
        version: string;
        license: string | null;
        repository: string | null;
        manifest_path: string;
    }[];
    resolve: {
        nodes: {
            id: string;
            deps: { pkg: string; dep_kinds: { kind: string | null }[] }[];
        }[];
    };
};

function rustPackages(): Package[] {
    const run = Bun.spawnSync([
        "cargo",
        "metadata",
        "--format-version",
        "1",
        "--locked",
        "--manifest-path",
        join(root, "src-tauri/Cargo.toml"),
    ]);
    if (run.exitCode !== 0)
        throw new Error(`cargo metadata failed:\n${run.stderr.toString()}`);
    const metadata: CargoMetadata = JSON.parse(run.stdout.toString());
    const packages = new Map(metadata.packages.map((p) => [p.id, p]));
    const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
    const app = metadata.packages.find((p) => p.name === "burnkit");
    if (!app) throw new Error("The burnkit crate is missing.");
    // Build scripts and proc macros run at build time only; the app links
    // its normal dependencies.
    const linked = new Set<string>();
    const pending = [app.id];
    while (pending.length) {
        const id = pending.pop() as string;
        if (linked.has(id)) continue;
        linked.add(id);
        for (const dep of nodes.get(id)?.deps ?? [])
            if (dep.dep_kinds.some(({ kind }) => kind === null))
                pending.push(dep.pkg);
    }
    linked.delete(app.id);
    return [...linked].map((id) => {
        const p = packages.get(id);
        if (!p) throw new Error(`${id} is not in the metadata.`);
        return {
            name: p.name,
            version: p.version,
            license: p.license ?? "not stated",
            source: p.repository ?? `https://crates.io/crates/${p.name}`,
            texts: licenseTexts(dirname(p.manifest_path)),
        };
    });
}

type Manifest = {
    name: string;
    version: string;
    license?: string | { type: string };
    repository?: string | { url: string };
    dependencies?: Record<string, string>;
};

function npmPackages(): Package[] {
    const found = new Map<string, Package>();
    const visit = (name: string, from: string) => {
        // Node resolution: the nearest node_modules folder that has it.
        let directory = from;
        for (;;) {
            const candidate = join(directory, "node_modules", name);
            if (existsSync(join(candidate, "package.json"))) {
                directory = candidate;
                break;
            }
            if (directory === root || directory === "/")
                throw new Error(`${name} is not installed.`);
            directory = dirname(directory);
        }
        const manifest: Manifest = JSON.parse(
            readFileSync(join(directory, "package.json"), "utf8"),
        );
        const key = `${manifest.name}@${manifest.version}`;
        if (found.has(key)) return;
        const license =
            typeof manifest.license === "object"
                ? manifest.license.type
                : manifest.license;
        const repository =
            typeof manifest.repository === "object"
                ? manifest.repository.url
                : manifest.repository;
        found.set(key, {
            name: manifest.name,
            version: manifest.version,
            license: license ?? "not stated",
            source: repository ?? `https://www.npmjs.com/package/${name}`,
            texts: licenseTexts(directory),
        });
        for (const dependency of Object.keys(manifest.dependencies ?? {}))
            visit(dependency, directory);
    };
    const app: Manifest = JSON.parse(
        readFileSync(join(root, "package.json"), "utf8"),
    );
    for (const dependency of Object.keys(app.dependencies ?? {}))
        visit(dependency, root);
    return [...found.values()];
}

function section(title: string, packages: Package[]) {
    packages.sort(
        (a, b) =>
            a.name.localeCompare(b.name) || a.version.localeCompare(b.version),
    );
    const lines = [
        `## ${title}`,
        "",
        "| Package | Version | License |",
        "| --- | --- | --- |",
        ...packages.map((p) => `| ${p.name} | ${p.version} | ${p.license} |`),
        "",
    ];
    // Identical texts are printed once, with every package they come from.
    const byText = new Map<string, string[]>();
    const withoutText: Package[] = [];
    for (const p of packages) {
        if (!p.texts.length) withoutText.push(p);
        for (const text of p.texts) {
            const users = byText.get(text) ?? [];
            users.push(`${p.name} ${p.version}`);
            byText.set(text, users);
        }
    }
    for (const [text, users] of byText)
        lines.push(
            `### ${users.join(", ")}`,
            "",
            "```text",
            text.replaceAll("```", "'''"),
            "```",
            "",
        );
    if (withoutText.length)
        lines.push(
            "### Packages without a license file",
            "",
            "These packages state their license in their manifest only. The license texts are at their sources.",
            "",
            ...withoutText.map(
                (p) => `- ${p.name} ${p.version}: ${p.license}, ${p.source}`,
            ),
            "",
        );
    return lines;
}

const notices = [
    "# Third-party notices",
    "",
    "<!-- Generated by tools/notices; do not edit. -->",
    "",
    "BurnKit is licensed under the GNU General Public License, version 3 or later; see LICENSE.",
    "",
    "It includes a modified copy of minipro-core (GPL-3.0-or-later) in `src-tauri/vendor/minipro-core`, with its chip catalog `infoic.xml` (GPL header, compiled from XGPro data) and logic IC catalog `logicic.xml` (no license header). Their redistribution terms are under review.",
    "",
    "BurnKit does not include Xgecu algorithm files or programmer firmware.",
    "",
    ...section("Rust crates", rustPackages()),
    ...section("npm packages", npmPackages()),
].join("\n");

if (process.argv.includes("--check")) {
    const current = existsSync(output) ? readFileSync(output, "utf8") : "";
    if (current !== notices) {
        console.error(
            "THIRD_PARTY_NOTICES.md is out of date. Run `bun run notices`.",
        );
        process.exit(1);
    }
} else {
    await Bun.write(output, notices);
}
