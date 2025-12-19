# kcs

Minimal terminal UI for browsing and switching Kubernetes contexts. Built with ratatui + crossterm.

## Installation

```bash
cargo install kcs
```

Or build from source:

```bash
git clone https://github.com/yourusername/kcs
cd kcs
cargo install --path .
```

## Usage

Simply run:
```bash
kcs
```

Use `j/k` or arrow keys to move, `Enter` to switch contexts, `q` or `Esc` to quit.

The tool displays:
- Current context marked with `*`
- Context name
- Cluster name
- Namespace

## Requirements

- `kubectl` must be installed and configured
- At least one Kubernetes context configured

## License

MIT
