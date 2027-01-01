# rproj

rproj sets up Roblox development tools and helps you create and maintain Luau projects on Windows through a desktop workbench and direct terminal commands.

## Install

Cargo installs the CLI and Desktop together on Windows. Use Rust 1.100.1 or
newer with MSVC and the Windows SDK. Check the active compiler with
`rustc --version`. If rustup selects an older compiler, run
`rustup toolchain install 1.100.1` and use
`cargo +1.100.1 install rproj --locked` for this install.

```powershell
cargo install rproj
rproj app
```

The first build can take several minutes. `rproj.exe` handles terminal
commands and runs tasks for Desktop. `rproj app` starts `rproj-desktop.exe`
from the same folder and returns control to your terminal. You can also open
`rproj-desktop.exe` directly without a console window. Both programs include
`rproj-core`.

Run `cargo install rproj --locked` to use the tested dependency versions.
For the CLI alone, use `cargo install rproj --locked --no-default-features`.

### Update rproj

Desktop checks crates.io at startup and when you select **Check for updates**.
For a crates.io install, choose **Update rproj**. Desktop checks the Windows SDK
and builds a tiny offline program with Cargo. If a check fails, follow the
guidance and retry. If Rust is too old, Desktop tries installed native
MSVC releases through rustup, newest numbered release first, then stable.
It uses the first passing toolchain for the update only. Your default stays
unchanged.

Save drafts, finish active work, stop Watch and choose **Restart to update**.
The update window shows elapsed time and the last build activity Cargo reported.
Some packages take several minutes. Desktop reopens after checking both programs.
If the build fails and the original pair still works, use **Open log** and
**Retry update** in Desktop. If verification fails, follow the repair
instructions in the update window. Keep your original Cargo installation root.
Let Cargo finish before signing out. If you force-close the progress window,
Cargo may keep running. Wait for it to finish before starting Watch or retrying.
Source builds can check versions but require a new source install.

If you used an earlier installer, check `where.exe rproj` in a new terminal.
Put the Cargo bin directory (normally `%USERPROFILE%\.cargo\bin`) ahead of
`%LOCALAPPDATA%\rproj\bin` on your user PATH. Old portable folders and
previously installed applications stay untouched.

## Quickstart

Create a project and start watching it from PowerShell using the default projects folder:

```powershell
rproj new my-first-game
cd "$env:USERPROFILE\Documents\RobloxProjects\my-first-game"
rproj watch
```

New Project guides you through setup and shows the destination before creation. If you chose a different projects folder, use the path shown there. Watch restores dependencies and keeps the Rojo sourcemap current.

## Requirements

- Windows with WinGet.
- Rust 1.100.1 or newer with Cargo for both Desktop and CLI-only installs. Desktop also needs MSVC build tools and the Windows SDK.
- Network access to install tools and packages.

**Public alpha.** Commands, configuration, and generated files can change between releases. [Changelog](CHANGELOG.md).

## Install from source

The repository version can be installed with:

```powershell
git clone https://github.com/chatarabdelilah/rproj.git
cd rproj
cargo install --locked --path .
```

## What rproj does

rproj connects two layers that are usually assembled by hand:

1. **Machine setup** installs and configures development applications, command-line tools, Roblox Studio plugins, and VS Code extensions.
2. **Project setup** turns your choices into a Roblox project with pinned tools, dependencies, editor settings, quality checks, and optional asset workflows.

It explains the available choices before applying them. It does not hide the underlying ecosystem: generated projects remain ordinary Rojo, Rokit, Wally, Luau, and Git projects that can be maintained without rproj.

Run `rproj app` to open the Windows desktop workbench. Bare `rproj` prints the command overview. Direct commands remain available from a terminal.

## Machine Setup

Open **Machine Setup** in the desktop app, or run `rproj setup` in an interactive terminal. Pick tools and applications by category, review the plan, then confirm before installation. Optional items start unchecked and saved choices carry forward. Unrecognized selections are retained without being installed.

Installations run sequentially. **Stop** in the desktop app or Ctrl+C in the CLI lets the active item finish before stopping. Cancelled or fatal attempts do not save machine selections. Completed attempts that encountered recoverable issues report warnings and save selections. Native installer dialogs and manual plugin or account steps may still appear.

Selecting catalog CLI tools runs Rokit first. Confirmed setup may replace a selected tool's global pin with its catalog pin. Project pins stay intact.

## Studio Plugins

In Windows source builds, open **Plugins** beside **Machine Setup** without a
project. The offline inventory lists seven catalog entries and local files in
`%LOCALAPPDATA%\Roblox\Plugins\` (`.rbxm`, `.rbxmx`, `.lua` and `.luau`). Use the
arrow keys to select a row, **Enter** for details, **Page Up** or **Page Down** to
scroll and **Escape** to return.
**Refresh local** discards the previous check and scans again.

```powershell
rproj plugins list
rproj plugins inspect rojo-plugin
rproj plugins inspect "file:My Plugin.rbxm"
rproj plugins check
```

Use the ID from `list` to inspect a file offline. **Check for updates** and
`rproj plugins check` request public GitHub metadata for the latest release and
up to ten recent releases per supported catalog source. Checks compare published
SHA-256 digests locally. They never upload plugin contents or download assets.
Only a unique match to a stable release can establish a file version. A filename,
Creator Store instructions or an unavailable checksum leaves the version unknown.
Even verified files remain unmanaged. Only Studio can confirm that a plugin loaded.
The inventory leaves files and Machine Setup selections untouched.
Remote or linked Windows folders are skipped. If the inventory exceeds the Desktop
response limit, Desktop shows a warning and `rproj plugins list` shows the full scan.

## Saved Setups

Open **Saved Setups** in the desktop app to inspect, edit, rename, duplicate, or reuse a named setup. **Use in New Project** loads the saved composition into a draft. Save a new named setup from **New Project → Review** during project creation, or use `rproj new <name> --save-setup <setup>`. The CLI also accepts `--like <setup>`.

Setups are stored in `<rproj config>/setups/<name>.toml`. Changed saves preserve unrelated fields and may reformat TOML. Rename and Duplicate preserve file bytes. Concurrent file changes require a reload before applying an edit.

## Ecosystems

| Layer | What rproj manages |
| --- | --- |
| Windows applications | Git, VS Code, Roblox Studio, Blender, Figma, and related prerequisites |
| CLI toolchain | Rokit plus pinned tools such as Rojo, Wally, Selene, StyLua, luau-lsp, Lute, jest-roblox, Asphalt, and Tungsten |
| Packages | Wally packages or no package manager, including UI, state, networking, data, testing, and ECS libraries |
| Roblox Studio | Development plugins selected during machine setup |
| VS Code | Recommended extensions and project-scoped settings |
| Generated project | Rojo mapping, source tree, dependency manifests, lint/format/type configuration, tests, CI, and asset configuration |

Use `rproj info` to browse the complete current catalog and `rproj info <key>` to inspect one entry.

## Commands

| Command | Purpose |
| --- | --- |
| `rproj` | Print the command overview |
| `rproj app [path]` | Open the desktop workbench, optionally at a project directory |
| `rproj new <name>` | Set up the machine when needed and create a project |
| `rproj setup` | Review or change machine-level tools |
| `rproj setup <tool>` | Set up one supported tool for the current project |
| `rproj configure [key]` | Configure a project tool, or choose what to configure |
| `rproj configure project` | Edit or reset the global Rojo tree inherited by future projects |
| `rproj upgrade` | Review every maintained-file change, then apply the current `rproj.toml` decisions |
| `rproj watch` | Restore dependencies and start the Rojo development loop |
| `rproj watch start` | Start persistent background sourcemap Watch on Windows |
| `rproj watch status / logs / stop` | Inspect or stop the single background Watch from any directory |
| `rproj serve` | [Serve a saved Rojo project](#serve-a-project-in-studio) in the foreground on Windows (unreleased) |
| `rproj serve start` | Start the same background server as Desktop on Windows (unreleased) |
| `rproj serve status / logs / stop` | Inspect Serve, read recent background output or stop background Serve on Windows (unreleased) |
| `rproj build` | [Build a Roblox place](#build-a-place) with Rojo on Windows (unreleased) |
| `rproj test [args]` | Run configured Jest tests, get Studio guidance for default TestEZ, or pass explicit arguments to Lute |
| `rproj copy` | Copy source files with path headers |
| `rproj info [key]` | Print the catalog or one named entry |
| `rproj --verbose ...` | Include commands and captured subprocess output |

### Project inspection, updates, and Watch

`rproj inspect [path] --json` reports schema-versioned declarations, lockfile
resolutions, package-file presence, tool pins, diagnostics, and configured actions.
It does not install tools or change project files. Human output is the default.
Watch now lists actual `wally.toml` aliases from every realm; `rproj.toml` retains
your saved composition choices. Watch restores dependencies but does not
automatically upgrade package requirements or tool pins.

Use `rproj updates [path]` to check direct Wally packages and project Rokit pins
on demand. The report shows local versions, the highest stable Wally release
within each requirement, and the highest stable release overall. Public GitHub
forks use their own releases. Custom registries and unavailable sources appear
with explanations. Add `--json` for the versioned report and Unix check time.
Partial reports exit successfully; failure to produce a report exits nonzero.

In the matching Windows desktop workbench, open **Dependencies** or **Tools → View
updates… → Check for updates**. Select one release and choose **Prepare review**
to see the declaration, lockfile or tool-pin changes. **Apply update…** asks for
confirmation. Local package edits and changes to another direct alias block
Apply. Stop Watch separately if it owns the selected project.

Assets 3D checks the installed Blender executable independently of old machine
setup selections. In an existing project, `rproj setup blender` creates a missing
`blender/scene.blend` and preserves an existing scene. Missing Blender is reported
before project creation; ordinary Upgrade does not generate binary asset files.

`rproj app [path]` opens `rproj-desktop.exe` beside the CLI. Keep the two executables together.

On Windows, `rproj watch start` runs that sourcemap Watch in the background after rproj closes. Only one project can run in the background per user. Use `rproj watch status`, `rproj watch logs`, and `rproj watch stop` from any directory. Stop finishes the active recovery command before skipping later work. During watching it terminates the owned process tree. Startup is manual; Watch does not restart after logout/reboot or failure. It does not run Rojo Serve.

### Serve a Project in Studio

**Windows Source Builds**

Use the [matching binaries built from source](#desktop-development-windows).
The published `0.29.1` alpha predates Serve. The CLI-only build also supports
Serve on Windows. Use a trusted project, external Rojo on `PATH` and the Rojo
plugin in Roblox Studio. VS Code is optional.

1. **Start** → Save your files. In Desktop, open **Overview → Serve** to use
   `default.project.json`. Use the arrow beside **Serve** to select another saved
   `*.project.json` or **Choose file…**. Use `Tab` and `Enter` for keyboard access.
2. **Connect** → Check the file and endpoint beside **Serving**. Choose
   **Copy address** or **How to connect**. Open the intended place in Studio, open the
   Rojo plugin, match the address and port and select **Connect**. Review the
   proposed changes before accepting them.
3. **Verify** → **Serving** confirms that the Rojo process rproj started is
   listening. The plugin confirms the Studio connection. Save a small change
   under a synced path and check it in the intended place.

**Direct Commands**

Run the source-built CLI from the project folder. Use `rproj serve` to stream
Rojo output in this terminal. Press `Ctrl+C` here to stop it. For a background
session with a custom project and a temporary port, use PowerShell...

```powershell
rproj serve start --project "Lobby Room.project.json" --port 34873
rproj serve status
rproj serve logs
rproj serve stop
```

Both start modes accept `--project` and `--port`. The defaults are the current
folder's `default.project.json` and the selected file's `servePort`, falling back
to `34872`. A session port from `1` through `65535` takes precedence. Serve passes
`--address 127.0.0.1`, reports any override of `serveAddress` and leaves the file
unchanged. Keep Rojo on loopback. It has no authentication.

**Ownership & Switching**

Desktop and the CLI share one rproj Serve session per Windows user. Use
`rproj serve status` from any folder to see the file, mode and endpoint.
Only the original terminal can stop foreground Serve. Background Serve started
from Desktop or `rproj serve start` survives closing either window. Reopen
Desktop to manage the same background server. Opening a different project
leaves it running. Starting the new project offers **Cancel** or
**Stop and switch**. rproj waits for confirmed shutdown before starting the next server.
In the CLI, run `rproj serve stop` first.

Servers started directly or by the VS Code extension stay under their own
controls. Choose a different port to run alongside them. Check which server
the Studio plugin is using before accepting changes.

**Working While Serving**

| Action | For the project being served |
| --- | --- |
| Watch | Wait for preparation to finish. A running sourcemap Watch can stay active. Stopping either leaves the other running. Stop Serve first if Watch needs to restore dependencies. |
| Build | Build uses the saved default project. Write outside all synced paths, including those in a custom Serve project. Use `rproj build -o ../artifacts/Game.rbxl` if needed. |
| Check | Run **Check** or `lute run check` with the project's quality script. |
| Test | Run prepared tests. Stop Serve first for dependency restoration or a required Jest configuration refresh. |
| Configure, Upgrade & dependencies | Stop Serve before changing tools, configuration or packages. |

Unrelated projects remain available. A shared synced folder still counts when
checking for conflicts. Stop Serve before changing mappings in quick succession.
Rojo can retain an earlier mapping after an invalid save, and rproj can miss a
short-lived mapping between checks.

**Recovery**

- **Missing inputs** → Restore Rojo on `PATH`, the reported source or the named
  package separately. Serve leaves dependencies and tool pins alone. Save and retry.
- **Busy port** → Choose **Retry** or **Use another port** in Desktop. Accept the
  suggestion or enter a port. If it becomes busy, choose again. The CLI exits
  nonzero without prompting. Its PowerShell retry preserves the mode and project.
  A fresh start uses the saved settings again.
- **Serve failed** → Activity expands on errors and stays collapsed during
  routine starts and stops if you closed it. Choose **View logs** or run
  `rproj serve logs` before retrying. Both show recent output for the latest
  background attempt. Check for private paths before sharing it. Fix the cause
  and choose **Retry** or run the command again. Foreground errors stay in the
  original terminal.
- **Cannot confirm startup or Stop** → Recheck `rproj serve status`. If detachment
  is blocked, start from a normal Windows terminal. If a nested launcher exits
  before rproj can verify ownership, put Rojo itself on `PATH`. If the owner is
  unresponsive, wait for verification before retrying. Never kill a process
  based on a port or an old process ID.
- **Sign-out or reboot** → Start Serve manually and reconnect the plugin.
  Desktop does not automatically restart Serve after failure or sign-in.

See the [Windows acceptance record](docs/rojo-serve-acceptance.md) for the
tested versions and outstanding Studio and Windows session checks.

### Build a Place

**Unreleased**

Use a [Windows source build](#desktop-development-windows) from `main`. The
published `0.29.1` alpha predates Build. Open a trusted project in Desktop or run
the newly built CLI from its folder. Both use external Rojo and only the saved
`default.project.json`. A separate `jest.project.json` stays out of the build.

1. **Binary** → Select **Overview → Build**. For a project named `MyGame`, the result
   is `build/MyGame.rbxl`. rproj creates the folder as needed.
2. **XML** → Open the arrow beside **Build** and choose **Build XML (.rbxlx)**.
   This writes `build/MyGame.rbxlx` once. The next **Build** uses binary again.
   Use `Tab` to reach either control and `Enter` to activate it.
3. **Find the place** → Open **Activity** for the saved path or choose
   **Show in Explorer** to select the file. Failures expand Activity with a
   recovery step.

Run either format from a terminal...

```powershell
rproj build
rproj build --format rbxlx
```

If the project name is missing or unsafe as a filename, rproj reports the fallback
to the folder name. If neither works, specify a path with `-o`. Relative paths start
in the current folder. Use a local destination outside source mounts and without
links. The `.rbxl` or `.rbxlx` extension selects the format and must match any
explicit `--format`.

For automation, save to a sibling folder and check the exit code before using the
place. Rojo prints its temporary filename before rproj finishes saving...

```powershell
rproj build -o ../artifacts/MyGame.rbxl
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
```

**Replacing a Place**

Desktop and the CLI share local records across restarts. Both replace an unchanged,
recognized output for the same project and destination. For an unfamiliar or edited
file, choose **Keep file** or **Replace** in Desktop. The CLI exits without prompting.
After reviewing the file, repeat the command with `--overwrite` or choose another
path. If the destination changes during the build, inspect it and retry even if you
already approved replacement. A recording warning on standard error means the place
was saved (exit `0`) and the next replacement needs consent.

**Recovery & Cancellation**

Restore Rojo on `PATH`, fix the saved project file or restore missing mounts and
dependencies with the project's usual tools, then retry. Build never installs tools
or synchronizes packages. A running Watch can stay active. Wait for startup or
recovery to finish and check `rproj watch status`.

You can cancel through the final checks. Choose **Cancel** even with Activity
collapsed, or press `Ctrl+C` in the CLI. Cancellation keeps the previous place
and leaves Watch running. Once saving begins, wait for the result.
If cleanup or recovery reports a leftover file, inspect it after Rojo stops.
A `.previous` file may contain your last good place. Recover it or move it to
safety before retrying.

### Projects

Projects lists recognized folders directly beneath the configured projects root, plus the launch directory when it contains `rproj.toml` or `default.project.json`. It does not recurse or follow linked child directories. Malformed projects stay visible with warnings; missing or unreadable roots are reported without creating folders.

Run `rproj app` to open **Home**. Choose **New Project**, **Open Project** or a recent
folder. Use `rproj app <path>` to open a project directly. Desktop starts in Dark
when `desktop.json` is absent. Open **Settings** from Home, the workspace or Catalog.
Choose System to follow Windows or select Light or Dark. Desktop saves changes
automatically. Use **Retry** if a change could not be saved. Project tool changes
still need review and confirmation in **Tools**.

With Activity collapsed, successful checks, tests and builds show a five-second notice.
Choose **View Activity** to see the output or dismiss the notice. You can turn
success notices off in **Settings**. Failures still open Activity.

Open **Activity** and press `Tab` until the output has a focus outline. Use the
arrow keys to scroll through long lines or move between rows. Use `Page Up` and
`Page Down` for larger steps, or `Home` and `End` to jump to the first or last row.
Press `Esc` in the output to collapse Activity and return focus to its button.

**Overview** shows project counts, diagnostics and configuration files. Run Check,
Test, Watch, Serve or Build only for projects you trust. Open **Project actions**
(the three dots) to edit packages and capabilities, review upgrades or copy source.
Returning Home keeps Watch and Serve with their original projects. Stop each one
that owns the project before changing its composition or configuration. Stop Watch
before Machine Setup. Use `rproj watch` for foreground Watch in a terminal.

Background states are Preparing, Watching, Stopping, Stopped, Failed, and Unresponsive. Start acknowledges Preparing; Watching requires successful recovery, initial sourcemap generation, and a spawned watcher. If the launcher prohibits process detachment, start from a normal Windows terminal. Unresponsive ownership blocks a replacement; rproj never kills a process using a cached PID. Watch logs retain two files of at most 1 MiB each under the user's local rproj data directory. Review tool output and local paths before sharing logs.

### Catalog

Search **Catalog** for packages, tools, capabilities, generated files, settings and
topics. Select a guide beside the results or open it full width in a compact window.
Use **Back** or `Esc` to retrace your steps. File guides explain what setup generates.
Check **Overview** for the files in the current project.

In Windows source builds, typing filters the bundled guides locally. Choose
**Search Wally** to send the search text to the public Wally registry. Expand
a full `scope/name` to see stable versions. A matching guide and project aliases
appear when available. Choose **Bundled guides** to return to offline browsing.
Searching does not install packages.

To add a package in an existing rproj Wally project, open **Dependencies**,
choose **Add package** and search Wally. Expand the full package name and
choose **Install** beside a stable version. Check the alias and placement.
New installs reserve bundled aliases for their matching packages, ignoring
letter case. Use a distinct alias for a fork. Existing fork pins keep their
aliases. For test packages such as Jest, choose **Edit packages & capabilities**.
Development packages require an existing compatible `DevPackages` mount.
Check which clients can access that mount before continuing.

Choose **Prepare review** to download and verify the package in temporary
storage. Check the exact pin, lock changes, generated files and any proposed
project or CI changes. Confirm only after reviewing the package source. Stop
Watch and Serve before applying. Desktop returns to the installed alias in
**Dependencies**. These changes are available in Windows source builds.

To manage a declared package, expand its row in **Dependencies**. Check
the declaration, locked version and installed files separately.

1. **Change version** pins a stable release exactly. Check the downgrade
   warning and your callers before choosing an older version.
2. **Update** opens the existing update checker. Check for updates and review
   the compatible or latest stable release.
3. **Restore files** rebuilds missing generated files across the project.
   Restore a missing or inconsistent `wally.lock` from version control first.
   Preserve local edits outside generated folders before trying again.
4. **Remove** deletes one direct alias. The review shows packages still needed
   by other dependencies. Check source that imports the alias. Use the grouped
   editor for dependencies owned by a testing capability.

Choose **Prepare review** and inspect the proposed changes. Press `Esc` in
the confirmation to keep reviewing. If Overview reports an interrupted
operation, preserve the project and the reported `.rproj-update-*` directory.
Compare its saved originals with the current files before repairing the
project. Move the recovery directory outside the project after reconciliation.
Refresh and prepare a new review.

Expand a recognized package in **Dependencies** and choose **View in Catalog**.
Use **Copy** for the plain Luau example. Adjust imports for the aliases and realms
in `wally.toml`. **Dependencies** returns to the expanded package from any related guide.

Run `rproj info` for the plain catalog listing or `rproj info <key>` for one entry.

### New Project

Choose **New Project** in the desktop app. Guided and Expert modes let you choose dependencies, packages and capabilities before reviewing the generated files. You can also reuse a saved setup. Confirm **Create** to write the project and any optional named setup. If another process claims the destination before Create, rproj refuses to overwrite it. Direct `rproj new <name>` uses terminal prompts.

### Tool configuration

Run `rproj configure selene`, `stylua`, `luau-lsp`, or `stylua-vscode` in the project directory. Existing settings are the prompt defaults; missing settings use catalog defaults. An unlisted or unsupported existing value is kept unless you explicitly agree to replace it. Keeping all existing settings unchanged avoids rewriting the file. TOML layouts the writer cannot safely modify are refused without saving; edit those files manually.

### Upgrade review

Run `rproj upgrade` in an interactive terminal to see proposed file diffs and confirm with a default-No prompt. The desktop **Upgrade Project** view also supports review. If a source file changes during review, Upgrade refuses the stale plan before writing.

Use `rproj upgrade --yes` to apply without an interactive prompt, with the same preservation and conflict checks.

## Generated project

The exact tree follows your choices. A full project can include:

```text
my-first-game/
|-- default.project.json
|-- rokit.toml
|-- wally.toml
|-- selene.toml
|-- stylua.toml
|-- .luaurc
|-- .gitattributes
|-- .gitignore
|-- rproj.toml
|-- src/
|   |-- client/
|   |-- server/
|   `-- shared/
|-- tests/
|-- jest.project.json (Jest Roblox only)
|-- jest.config.json (Jest Roblox only)
|-- .lute/check.luau
|-- .github/workflows/ci.yml
|-- figma/
|-- asphalt.toml or tungsten.toml
`-- .vscode/settings.json
```

`rproj.toml` records the current project decisions used by `rproj upgrade`. During alpha, re-scaffolding is preferred when the schema changes substantially.

## Testing

Testing is optional. Wally projects can choose either **Jest Roblox** or **TestEZ**; dependency-free projects use TestEZ because Jest Roblox is distributed as Wally development packages. The choice is written explicitly to `rproj.toml`, and `rproj upgrade` never migrates one runner to the other.

For a Jest Roblox project, run:

```powershell
rproj test
rproj test -t inventory
```

Run TestEZ specs in Roblox Studio with TestEZ Companion. For Lute-native tests, use explicit arguments such as `rproj test -- tests`. Generated TestEZ CI runs the quality gate. If an earlier generated workflow ran native Lute tests, keep an explicit Lute step for those tests when reviewing an upgrade.

Jest Roblox installs the official `Jest` and `JestGlobals` packages under `[dev-dependencies]`, mounts them as `ReplicatedStorage.devPackages` in both Rojo project files for type analysis (the disk folder remains `DevPackages`), keeps test mounts out of `default.project.json`, and builds tests through the generated `jest.project.json`. After choosing Jest, choose **Local Studio** or **Open Cloud**. Local Studio uses jest-roblox's hidden `studio-cli` backend and requires Roblox Studio to be installed, logged in, and accompanied by `JestRobloxRunner.rbxm`. rproj installs or refreshes that plugin when a local Jest project is created; rerun `rproj setup` if installation was interrupted. Explicit backend and workspace arguments are forwarded to jest-roblox unchanged.

Local Studio projects run tests before pushing and generate CI with quality checks only. Open Cloud projects use that backend for `rproj test` and include tests in generated CI, without a separate enable variable. For Open Cloud, add repository secret `ROBLOX_OPEN_CLOUD_API_KEY` and repository variables `ROBLOX_UNIVERSE_ID` and `ROBLOX_PLACE_ID`. The API key needs `universe-places:write`, `universe.place.luau-execution-session:write`, and `memory-store.sorted-map:read`/`memory-store.sorted-map:write`; the last pair carries streamed GitHub Actions results. Cloud CI fails with the missing names instead of silently skipping tests. Use a dedicated test place: the runner uploads its test build to the configured place. Queue scopes are unnecessary for rproj's generated single-session CI. Workspace or parallel sharding modes passed through `rproj test [args]` additionally require `memory-store.queue:add`, `memory-store.queue:dequeue`, and `memory-store.queue:discard`.

To migrate an existing project, run `rproj upgrade`, then change your own test imports from `ReplicatedStorage.DevPackages` to `ReplicatedStorage.devPackages`; upgrade does not rewrite user source. The Jest project omits Lighting and enables `ServerScriptService.LoadStringEnabled`; the default project retains its own settings.

The execution choice is saved in project records and saved setups: `[capabilities] test = "jest-roblox"` means Local Studio; `test = "jest-roblox-open-cloud"` means Open Cloud. Existing records keep local execution. To change an existing project, update that choice and run `rproj upgrade`; use a CLI `--backend` argument for a one-run override. Cloud runs also need the Roblox credentials available in the invoking environment.

`jest.config.json` is merge-managed: rproj owns `backend`, `rojoProject`, `jestPath`, and `test.projects`, while preserving other valid JSON fields for filters, coverage, snapshots, and runner options. `jest.project.json` is fully generated from the current production project and is refreshed by `rproj test`, `rproj watch`, and `rproj upgrade`.

## Project template

Open **Project Template** in the desktop workbench or launch it with `rproj configure project`. Edits apply to future projects and are stored at `<rproj config>/templates/default.project.json`.

Use the Explorer and Inspector for tree and property edits, or **Advanced JSON** for the whole document. **Review changes…** shows the proposed changes before Save. Invalid JSON stays available for repair, and external changes require **Reload from file**. Confirming **Restore built-in** removes the custom override.

Required source mounts and the DataModel root are protected. Rojo validates the reviewed template. Install the global fallback with `rokit add --global rojo` if needed.

## Behavior and scope

- rproj asks before optional machine-level installation and project generation.
- The project directory is created only after the final creation confirmation. Cancelling project choices leaves no project directory; if another process creates the destination while you answer, creation refuses to reuse it.
- Use `--verbose` for underlying commands and captured output. Build and foreground
  Serve stream Rojo output by default.
- Existing user-owned configuration is preserved where a command supports merging. Unreadable configuration is refused rather than replaced.
- The current implementation targets Windows. Cross-platform support is not claimed.
- rproj is a development orchestrator, not a package registry, build system, game framework, or Roblox Studio replacement.

## Development

### Diagnostic logs

Commands that start a diagnostic session write a local `.txt` log and print its path
on stderr. Review the file for private paths or names before sharing it. Logs include choices, steps, and errors, but omit
credentials-related fields, raw keystrokes, source/clipboard contents, and raw
external-tool output. Nothing is uploaded automatically.

See [diagnostic logs](https://github.com/chatarabdelilah/rproj/blob/main/docs/archive/diagnostic-logs.md)
for location, limits, and opt-out.

### Checks

```powershell
cargo test --locked --no-default-features
cargo +1.100.1 test --locked --features desktop-tests --bin rproj-desktop
cargo +1.100.1 clippy --locked --features desktop-tests --all-targets -- -D warnings
cargo +1.100.1 package --locked -p rproj-core -p rproj
```

### Desktop development (Windows)

```powershell
cargo +1.100.1 build --locked --bins
./target/debug/rproj.exe app "C:/path/to/project"
```

The codebase separates CLI dispatch, decision modeling, catalogs, command orchestration, and filesystem/process steps. See [Architecture](https://github.com/chatarabdelilah/rproj/blob/main/docs/architecture.md), [Development plan](https://github.com/chatarabdelilah/rproj/blob/main/docs/plan.md), [UX redesign](https://github.com/chatarabdelilah/rproj/blob/main/docs/archive/ux-redesign.md), and [Release process](https://github.com/chatarabdelilah/rproj/blob/main/docs/releasing.md).

## Support

[![crates.io](https://img.shields.io/crates/v/rproj.svg)](https://crates.io/crates/rproj)
[![license](https://img.shields.io/crates/l/rproj.svg)](#license)
[![Buy Me a Coffee](https://img.shields.io/badge/Support-Buy_Me_a_Coffee-FFDD00?logo=buy-me-a-coffee&logoColor=000)](https://buymeacoffee.com/mractr)

Support continued development through [Buy Me a Coffee](https://buymeacoffee.com/mractr).

## License

MIT © Chatar Abdelilah
