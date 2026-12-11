# Getting around this Mac

How a person does common things on macOS, as `mycut screen` moves. Read the map (`mycut screen`, `--app Finder`, `--app Dock`) before each move; numbers change whenever the screen does. Coordinates from one map (`@x,y`) work with any action, so you can drag from a Finder thing to a Dock thing.

## Spaces: get to the desktop first

Claude often runs full screen in its own Space, where the Dock and the desktop are hidden. Before recording, switch to the main desktop:

```bash
mycut screen key ctrl+left       # one Space to the left; repeat if needed
mycut screen --app Dock          # the Dock lists items once you're there
```

At the end, `mycut screen key ctrl+right` goes back. Never record Claude's own window.

## Finder and the desktop

- `mycut screen --app Finder` lists open menus first, then the front Finder window, then the desktop (`scrollarea "desktop"`) and its icons by name.
- New folder on the desktop: right-click an empty spot (`mycut screen click X,Y --right`), read the map, click `menuitem "New Folder"`. The folder appears as "untitled folder" with its name ready to edit: type the name (`mycut screen type "hello-go"`) and press `return`.
- Shortcut alternative: click an empty desktop spot, then `cmd+shift+n`.
- Rename something: click it once, press `return`, type, `return`.
- Open: double-click (`mycut screen click N --double`). Move to Bin: `cmd+backspace`.
- Go to a folder by path: `cmd+shift+g`, type the path, `return`.

## The Dock

- Items show as `dock item "Visual Studio Code"`.
- Drop a folder on an app's Dock icon to open it in that app: `mycut screen drag <folder> <x,y of the dock item>`. The pointer dips to the bottom edge on the way, so the Dock appears even when it hides.
- Click a Dock icon to open or bring up the app.

## Visual Studio Code

No `code` command is installed; open things through the Dock or File menu.

- Before opening a new folder for a recording, give it a `.vscode/settings.json` (made outside the recording, with the shell) so typed code lands exactly as typed and reads well on video:

  ```json
  {
    "editor.fontSize": 20,
    "terminal.integrated.fontSize": 17,
    "editor.autoClosingBrackets": "never",
    "editor.autoClosingQuotes": "never",
    "editor.autoClosingOvertype": "never",
    "editor.autoSurround": "never",
    "editor.autoIndent": "none",
    "editor.formatOnType": false,
    "editor.quickSuggestions": { "other": false, "comments": false, "strings": false },
    "editor.suggestOnTriggerCharacters": false,
    "editor.acceptSuggestionOnEnter": "off",
    "editor.parameterHints.enabled": false,
    "editor.minimap.enabled": false,
    "workbench.startupEditor": "none"
  }
  ```

  This touches only that folder, never the owner's own VS Code settings. With it, type indentation yourself (a tab is `\t` in `mycut screen type`).
- Opening a new folder asks "Do you trust the authors of the files in this folder?". Click `Yes, I trust the authors` (it's the folder you just made).
- New file: `cmd+n`, then `cmd+s`, type the file name (like `main.go`), `return`. Or use the New File button by the folder name in the Explorer.
- Save `cmd+s`. Terminal: ``ctrl+` `` (the key is `` ctrl+` ``). Bigger text for a moment: `cmd+=`, back with `cmd+-`.
- Quit: `cmd+q`. If it asks about a running terminal, choose to terminate.
- VS Code may suggest extensions (like Go) in a corner pop-up. Ignore it or close it; don't install anything.

## Terminal

- Run a Go file from its folder: `go run main.go`. Go is installed (`/usr/local/go/bin/go`).
- When a program asks a question, type the answer and press `return`.
- Clear the screen: `cmd+k`.

## Everyday shortcuts

| Do | Keys |
|---|---|
| Switch app | `cmd+tab` |
| Close window / quit app | `cmd+w` / `cmd+q` |
| Copy, paste, undo | `cmd+c`, `cmd+v`, `cmd+z` |
| Spotlight (open anything by name) | `cmd+space`, type, `return` |
| Previous / next Space | `ctrl+left` / `ctrl+right` |
| Mission Control | `ctrl+up` |
| Close a menu or dialog | `escape` |
