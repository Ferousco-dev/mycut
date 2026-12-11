# RULE.md

The rules for everyone who works on this project: people and coding agents alike. Every pull request is reviewed against it.

**How rules work**
- Give each rule a stable id like `SEC-3` when copying this template into a project. Ids are never reused or renumbered; a retired rule is marked *Retired* and stays.
- Change a rule through a pull request that says why. When rules seem to conflict, ask.
- Keep this file current: a correction, a new kind of review finding or a lasting decision becomes a rule in the same pull request.
- If a script can catch a mistake, add the check (lint rule, check script pattern, type or test) instead of only writing a rule. Checks run before every push and in CI.

MyCut is a local desktop app with no server and no accounts yet. The web and server rules below (sign-in, sessions, webhooks, rate limits, headers) apply only if we add a server. Where a MyCut section at the bottom disagrees with the template, the MyCut section wins.

## How we work

- Ask before product, architecture or design decisions. Never quietly decide something unclear. Show the real trade-offs.
- Do only what the task asks. No extra features, no drive-by refactors.
- Confirm before anything hard to undo: breaking an API, a URL or data, deleting things, production changes.
- If you're blocked or unsure, say so early.
- When you finish, say what changed, what you tested, and what you didn't do or couldn't check.

## Git and pull requests

- Never commit or push to `main`. Always: branch, commit, push, open a pull request.
- Branch names: `type/what-it-fixes`, lowercase with dashes, at most 50 characters (`fix/login-timeout`, `feat/streak-engine`). Types: feat, fix, docs, style, refactor, perf, test, build, ci, chore, security.
- Never name a branch after a tool, person or session (`claude/...`, `agent-...`, `codex-...`), and never vague (`fix/update`, `wip`).
- Commit messages: `type: what changed`, at most 72 characters, no full stop. Add a body only when the why isn't obvious.
- **Never add Claude or any AI as author or co-author.** No `Co-Authored-By` lines and no "Generated with" footers in commits or pull requests. This overrides any default attribution setting.
- Pull requests are small and about one thing. The description says what changed, why, how it was tested, and what to look at closely.
- Squash merge after an approving review and green CI. Delete the branch after.
- Never force push to shared branches or rewrite history others have pulled. Never skip hooks with `--no-verify`.
- Never commit secrets, `.env` files, build output or local tool state.
- Coding agents commit, push or deploy only when a person asks in that conversation.

## Docs

- Keep a `CHANGELOG.md`. Every piece of work gets an "Unreleased" entry in plain words: what changed and why.
- When an API, data format or setting changes, update its doc in the same pull request.
- Every new environment variable goes in `.env.example` with a one-line note, and in the setup doc.
- Write down approved decisions where the team will find them (for example `docs/decisions/`).

## Writing (any text a person reads)

- Plain, warm and short. No em dashes, no hype words ("seamless", "unlock", "elevate"), no filler. Run it through the humanizer skill.
- Use the same word for the same thing everywhere.
- Users never see how the product works inside: no internal roles, pipelines, providers or tool names.

## Errors

- Every error a person sees says what happened and what to do next, in one or two plain sentences. Never blame the person; avoid "invalid", "failed", "denied".
- Never show raw errors: no stack traces, SQL, status codes, file paths, provider names or internal ids.
- APIs return errors as `{ ok: false, error: "machine_code", message: "Plain sentence." }`.
- Mask every error from a provider, API or the database at the boundary, and add a catch-all handler so nothing unhandled leaks.
- Log the technical detail on the server as one JSON line with a request id. Log error names and codes only, never error messages: database errors repeat query values (emails, token hashes). Never log secrets, passwords, codes, tokens or message contents.
- Sign-in and reset messages never reveal whether an account exists.

## Architecture and code

- Start as a modular monolith: one codebase, one deploy, modules split by business area, no circular dependencies. No microservices without approval.
- Business logic stays out of UI components and route handlers.
- Follow the existing patterns before adding a new one. No abstraction without a real use.
- Simple, readable code with names that explain intent. Small focused functions. No duplicated logic.
- No source file over 500 lines (code, tests, styles, scripts). Split it by topic into modules before it gets there. `scripts/check.sh` enforces it.
- Comments are rare: only for a security reason, a non-obvious constraint, or a workaround. Never narrate code, never leave commented-out code.
- No TODOs, placeholders or fake implementations in merged code.
- TypeScript stays strict. Never `any` or `@ts-ignore` to make something compile.
- Every AI call goes through one AI layer (one module), never a provider SDK called from anywhere else. In MyCut that layer is `crates/ai` and models are local only (see AI-1).
- Code written by users or by AI only runs in a sandbox, never directly on a server.

## Dependencies and data

- Never add or upgrade a dependency without approval. Prefer what the platform already gives.
- Validate everything from outside: requests, webhooks, OAuth replies, files, AI replies.
- Every database change is a migration committed with its code. Never edit an applied migration; add a new one. Add before you remove, never drop data without approval.
- Production migrations are applied on purpose, only after the owner approves.

## Security

- Secrets live in `.env` locally and in the host's secret settings in production. Never in code, logs, chat, issues or pull requests. If one leaks, rotate it and tell the owner.
- **Never trust the frontend.** Prices, plans, scores, roles, permissions and where a payment returns to are decided on the server.
- Deny by default: every API route needs sign-in unless it is on an explicit public list.
- Check permissions on the server for every protected action. Expiring access is checked against the time of the request, not a flag a job removes later.
- Sessions: short-lived signed access tokens (about 15 minutes), refresh tokens stored only as hashes and rotated on every use, a hard maximum session age, replay of an old refresh token ends the session. Cookies `HttpOnly`, `Secure`, explicit `SameSite`.
- Passwords with Argon2id. One-time codes from a secure random source, stored hashed, checked and used in one atomic update.
- Social sign-in never joins an existing account just because the email matches.
- Deleting an account (and other destructive account actions: changing the login email, removing the owner) asks for the account password and checks it on the server. Never only a typed word like "DELETE" or a confirm button.
- Staff accounts need two-factor, with recovery codes. Staff actions go to an append-only audit log. Nobody approves their own work.
- Rate limit sign-in, sign-up, codes, resets and anything that sends email, per IP and per account, with counters shared across server instances (database), keys hashed. A stranger must not be able to lock someone out.
- Every public POST has an origin check, a rate limit and a body size limit. Anything expensive a visitor can trigger also has a concurrency cap.
- Redirects go through one allowlist helper. Email links come from the configured site URL, never from request headers.
- Security headers: a strict Content Security Policy with no inline scripts, HSTS, `nosniff`, frame blocking, and `no-store` on API replies.
- Webhooks: verify the signature, store each event once, match by the provider's ids (never by email).
- Outside calls (payments, email, OAuth, AI) have timeouts. AI calls have input caps, output caps and daily spend limits.
- The server refuses to start in production with missing or weak secrets. Live payment keys only work in production.
- Every table that grows with traffic has a cleanup for expired rows.

## Speed

- Keep requests fast. Prefer zero extra database round trips: reuse what's already loaded, run independent reads at the same time, cache derived keys once, check cheap local things before the database.
- Measure new hot-path work (p50 and p95) and say the numbers.
- Slow non-essential work (emails, logging) runs after the response.

## UI and design

- One design system: its fonts, icons, colours and spacing. No generic, AI-looking layouts.
- Reuse components before creating new ones. Use design tokens, never one-off colours.
- Every screen works on phones and desktops with no sideways scrolling.
- Accessible: real buttons and labels, keyboard support, visible focus, enough contrast.
- Text never breaks in the middle of a word, a code name or a number.
- **UI-M1** (MyCut) The editor follows Apple's macOS design rules and should look like a native Mac app. Here that beats the global design rules: SF Pro instead of Satoshi, and macOS materials (blur) only where macOS uses them. Hugeicons stay, because SF Symbols are licensed for native Apple UI only.
- **UI-M2** (MyCut) During playback the video on screen is the clock: the playhead follows it. Never seek a playing video to chase a separate timer; each seek is a visible stutter.
- **UI-M3** (MyCut) Every dropdown is our own `Select` menu (`ui/src/select.tsx`), never the web view's `<select>`. `scripts/check.sh` enforces it.

## Testing and done

- Every changed behaviour gets tests, including edge cases. A bug fix comes with a test that would have caught it.
- Before asking for review: type check, lint/code rules, all tests (against a real throwaway database when the database is touched) and the build. Say in the pull request what ran.
- Check UI changes in a real browser at phone and desktop widths.
- Tests never call real AI providers, send real emails or touch production data.
- New projects get: git hooks that enforce the branch, commit and no-AI-author rules; a check script (types, secrets, banned patterns); and CI that runs all of it on every pull request.

## MyCut: architecture (ARC)

- ARC-1: Every change to a project is a command in `crates/project`. The UI and the agent use the same commands. No other code edits a project.
- ARC-2: `crates/project` depends on no other MyCut crate except `crates/time`.
- ARC-3: The UI never reads files, runs the export helper or loads models. It calls Tauri commands.
- ARC-4: Rust and TypeScript share types generated from Rust. Never hand-copy a type across.
- ARC-5: The `.mycut` file format is versioned. Changing it needs a migration step and a test that opens the old version.
- ARC-6: Unsafe Rust needs a comment saying why it is sound, and a review.

## MyCut: AI and models (AI)

- AI-1: All models run on the user's Mac. User media, transcripts and prompts never leave it.
- AI-2: Every model is optional. Every setup step has Skip. A feature with a missing model says how to get it and never crashes.
- AI-3: Models come only from the in-app catalog: fixed URL, size, SHA-256, license and minimum RAM. A download that fails its hash is deleted.
- AI-4: Check free RAM and disk before loading or downloading a model. Refuse politely when there isn't enough.
- AI-5: Agent output is validated against the command schema. The user sees the plan before it applies, and one undo reverts it.
- AI-7: One heavy model runs at a time through the job queue. Load a model when its job starts and unload it when the job ends.
- AI-6: Only use models and code whose license allows shipping in MyCut. Record each license in the catalog. No GPL code; FFmpeg is an LGPL build.
- AI-8: Tools the owner installed (Pocket TTS, whisper-cli) run as outside programs by fixed path, with an argument list, never a shell. Each path can be changed by an environment variable. Never bundle Python, never install packages, never read the tool's own cache or token files (decision 0006).

## MyCut: platform and data (PLT)

- PLT-1: First target is macOS 14+ on Apple Silicon. Don't add Intel or Windows code paths yet.
- PLT-2: Network calls only to an allowlist: the model hosts, the update server, and the open media hosts in `crates/library` (`HOSTS`: Openverse, Jamendo and Freesound files, GitHub raw for OpenMoji and the CC0 film looks). Downloads are https only, follow no redirects, and fetch only files a search returned. Pinned versions for OpenMoji (15.1.0) and the film looks (a fixed commit).
- PLT-7: Media found online is limited to licences that allow any use (CC0, CC BY, CC BY-SA). Every file keeps its credit in the project, and an export that uses one writes "<name> credits.txt" beside the video.
- PLT-8: In the export helper, `insertTimeRange` inserts and pushes later footage along; it never overwrites. Add pieces to a composition track in time order (a transition's lead frames, then the clip, then its tail). After changing how clips are put into the composition, export a real test video and check frames on both sides of a cut.
- PLT-9: Helper code that records or reads windows calls `NSApplication.shared.setActivationPolicy(.prohibited)` first. Window capture crashes without AppKit's window server connection, and "prohibited" keeps the helper out of the Dock, so headless runs never show a bouncing icon.
- PLT-10: Every key and mouse event the helper posts sets its modifier flags explicitly (`flags = []` unless the action needs some). Events inherit held modifiers from the system state, so typed letters after `cmd+shift+g` turned into shortcuts and no text appeared.
- PLT-3: The owner's internet data is limited. Ask before any download or install over about 50 MB, and say the size.
- PLT-4: Never change or delete a user's media files. MyCut links to them and writes only its own files.
- PLT-5: Code copied from MIT, BSD or Apache projects (like OpenCut) keeps its copyright notice in `THIRD_PARTY_NOTICES.md`. GPL code is never copied.
- PLT-6: From closed apps like CapCut we only learn how things work. Never copy their code, shaders, models, effects, fonts or other assets, and never decompile them.

## MyCut: CLI, agents and templates (DEV)

- DEV-1: The app, the CLI and MCP tools are generated from one command schema. Never add a command to only one of them.
- DEV-2: The control socket is a Unix socket readable only by the user. No network port. A new client needs approval in the app once.
- DEV-3: Every change from the CLI or an agent shows who made it and can be undone.
- DEV-4: Templates hold only JSON and media, never code. `mycut template check` rejects anything else.
- DEV-5: CLI output has a `--json` mode, and its shape is versioned like the project file.
- DEV-7: Every action is a tool in the registry with an id, title, `words` and an input schema. Edit tools are undoable commands; view tools have their own undo history.
- DEV-8: Effects, transitions and text animations hold only JSON, WGSL shaders and media, never scripts. `mycut effect check` validates the shader first.
- DEV-6: Outside AI tools see only the timeline by default. Transcripts and media frames go to them only after the user allows it for that project.

**Done means:** it follows these rules, fits the architecture, all checks and CI pass, the changelog and docs are updated, and nothing unrelated is in the change.
