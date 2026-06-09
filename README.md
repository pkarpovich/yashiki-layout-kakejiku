# yashiki-layout-kakejiku

Vertical layout engine for the [yashiki](https://github.com/typester/yashiki) window manager, made for portrait monitors. Named after kakejiku (掛軸), the vertical hanging scroll.

Windows are arranged as horizontal rows: one main row takes `main-ratio` of the height (2/3 by default, at the bottom), the remaining windows split the rest evenly.

```
┌──────────────┐
│   stack #1   │  1/3
├──────────────┤
│              │
│     main     │  2/3
│              │
└──────────────┘
```

With three or more windows the stack area splits into equal rows; the main row keeps its ratio.

## Install

```sh
brew install pkarpovich/apps/yashiki-layout-kakejiku
```

Or build from source:

```sh
cargo install --path .
```

When installed via brew the binary lands next to yashiki itself, so no extra
exec path setup is needed. For a cargo install, make sure the binary is
discoverable by yashiki first:

```sh
# ~/.config/yashiki/init
yashiki add-exec-path --append "$HOME/.cargo/bin"
```

Then select the layout:

```sh
yashiki bind alt-v layout-set kakejiku
```

## Commands

Send via `yashiki layout-cmd --layout kakejiku <cmd> [args]`:

| Command | Args | Description |
|---------|------|-------------|
| `set-main-ratio` | `<0.1-0.9>` | Main row share of the height (default 0.667) |
| `inc-main-ratio` | `[delta]` | Increase ratio (default 0.05) |
| `dec-main-ratio` | `[delta]` | Decrease ratio |
| `set-main-position` | `top\|bottom` | Where the main row lives (default bottom) |
| `toggle-main-position` | | Flip main row top/bottom |
| `set-inner-gap` | `<px>` | Gap between rows |
| `inc-inner-gap` / `dec-inner-gap` | `[delta]` | Adjust gap |
| `zoom` | `[window_id]` | Promote window to the main row |

## License

MIT
