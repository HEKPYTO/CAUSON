# completions

Completion files for the `causon` command in Bash, Zsh, and Fish.

| Shell | File | Install path |
| --- | --- | --- |
| Bash | `completions/causon.bash` | `$HOME/.local/share/bash-completion/completions/causon` |
| Zsh | `completions/_causon` | `$HOME/.local/share/zsh/site-functions/_causon` |
| Fish | `completions/causon.fish` | `$HOME/.config/fish/completions/causon.fish` |

## Install

Run from the repository root.

Bash:

```bash
mkdir -p "$HOME/.local/share/bash-completion/completions"
cp completions/causon.bash "$HOME/.local/share/bash-completion/completions/causon"
```

Source it in the current shell without installing:

```bash
source completions/causon.bash
```

Zsh:

```bash
mkdir -p "$HOME/.local/share/zsh/site-functions"
cp completions/_causon "$HOME/.local/share/zsh/site-functions/_causon"
```

Keep `$HOME/.local/share/zsh/site-functions` in `fpath` before `compinit` runs.

Fish:

```bash
mkdir -p "$HOME/.config/fish/completions"
cp completions/causon.fish "$HOME/.config/fish/completions/causon.fish"
```

## Coverage

Completion covers the `causon` command, the `analyze` and `help` subcommands, root and `analyze` help and version flags (`-h`, `--help`, `-V`, `--version`), and every other `analyze` option: `--source`, `--target`, `--window`, `--hop`, `--estimator`, `--lags`, `--surrogates`, `--alpha`, `--seed`, `--format`, and `--verbose`. After `causon help`, completion offers only `analyze`. `--estimator` completes `discrete`, `ordinal`, `kernel`, and `ksg`. `--format` completes `jsonl` and `table`. Positional input completes files.

## Related documentation

- [Project README](../README.md)
- [CLI reference](../src/cli/README.md)
- [Manual page](../man/README.md)
- [License](../LICENSE)
