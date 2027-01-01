# man

`man/causon.1` is the roff manual page for `causon`.

## View

From the repository root:

```bash
man -l man/causon.1
```

## Install

Install for the current user:

```bash
mkdir -p "$HOME/.local/share/man/man1"
install -m 644 man/causon.1 "$HOME/.local/share/man/man1/causon.1"
man causon
```

If `man causon` does not find the page, add `$HOME/.local/share/man` to `MANPATH`.

Install system-wide:

```bash
sudo mkdir -p /usr/local/share/man/man1
sudo install -m 644 man/causon.1 /usr/local/share/man/man1/causon.1
man causon
```

## Coverage

The page documents the command synopsis and subcommands, options and defaults, short and long help and version flags, estimator parameters and minimum lengths, the stationarity assumption, deterministic output, output formats, exit codes `0`, `1`, and `2`, examples, limitations, and license.

## Related documentation

- [Project README](../README.md)
- [CLI reference](../src/cli/README.md)
- [JSON Schema](../schema/README.md)
- [License](../LICENSE)
