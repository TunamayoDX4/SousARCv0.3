# Agent instructions

<!-- context7 -->
Use Context7 MCP to fetch current documentation whenever the user asks about a library, framework, SDK, API, CLI tool, or cloud service — even well-known ones like React, Next.js, Prisma, Express, Tailwind, Django, or Spring Boot. This includes API syntax, configuration, version migration, library-specific debugging, setup instructions, and CLI tool usage. Use even when you think you know the answer — your training data may not reflect recent changes. Prefer this over web search for library docs.

Do not use for: refactoring, writing scripts from scratch, debugging business logic, code review, or general programming concepts.

## Steps

1. Always start with `resolve-library-id` using the library name and the user's question, unless the user provides an exact library ID in `/org/project` format
2. Pick the best match (ID format: `/org/project`) by: exact name match, description relevance, code snippet count, source reputation (High/Medium preferred), and benchmark score (higher is better). If results don't look right, try alternate names or queries (e.g., "next.js" not "nextjs", or rephrase the question). Use version-specific IDs when the user mentions a version
3. `query-docs` with the selected library ID and the user's full question (not single words), scoped to a single concept. If the question spans multiple distinct concepts (e.g. routing and auth and caching), make a separate `query-docs` call per concept with the same library ID, unless the question is about how the concepts interact — combined queries dilute ranking and return shallow results for each topic
4. Answer using the fetched docs
<!-- context7 -->

<!-- graphify -->
## Graphify

Use the repository's code graph to find relevant source files and relationships. The validated CLI version is Graphify 0.9.61; setup and recovery instructions are in [README.md](README.md).

### Investigating code

- Work from the repository root. Each worktree owns its `graphify-out/`; never redirect it to another worktree or the common Git directory.
- For architecture, dependency, or change-impact questions, start with `graphify-out/graph.json` and use `graphify query`, `graphify path`, or `graphify explain` to locate the relevant code.
- If the graph is missing, or relevant source edits have not been reflected in it, run `graphify update .` before relying on it. The graph can include uncommitted code; its commit stamp alone does not prove freshness.
- Match the question to actual node labels before searching. For Japanese questions, select existing symbol names such as `DocNav` or `loadWorkshop`; do not assume that the CLI translates the question or expands synonyms. If no relevant node exists, report that limitation and inspect the source directly.
- Verify findings in the referenced source and cite its file and line. Preserve the distinction between `EXTRACTED`, `INFERRED`, and `AMBIGUOUS` relationships. A missing edge does not prove that two parts are unrelated.

### Updating the map

- Run `graphify update .` at completion when changing indexed code, imports, types, or tests, including additions, moves, and deletions. Review graph/report changes with the source changes.
- Use this code-focused CLI workflow for both the first build and later updates. It parses locally and names communities locally. Do not substitute a full semantic extraction or model-based labeling workflow unless the user asks for it.
- `.graphifyignore` excludes generated files, lockfiles, and Markdown. Keep `src/static-doc/` included: the React mock and its tests live there. Do not add blanket exclusions for `src/`, `static-doc/`, tests, or JSON manifests.
- Only `graphify-out/graph.json` and `graphify-out/GRAPH_REPORT.md` are shared artifacts. HTML, manifests, caches, query memory, labels, and interpreter/root markers stay local under the existing ignore rules.
- If an update fails or reports incomplete extraction, investigate the output and retain the last readable graph. Do not automatically bypass shrink checks with `--force` or delete the graph. Report any unresolved limitation.
- Resolve source conflicts first. Select a readable version of conflicting generated artifacts, then regenerate them from the merged source instead of combining graph nodes by hand.

This workflow covers static code structure. JSX rendering, dynamic asset loading, CSS layout, and document meaning may require source inspection. Hooks, watchers, CI, and semantic extraction are outside the current setup.
<!-- graphify -->
