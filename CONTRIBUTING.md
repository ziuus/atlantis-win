# Contributing to Atlantis (Windows)

Thank you for your interest in contributing! This document provides guidelines for contributors to the Windows edition.

## Quick Start

1. **Fork** the repository
2. **Clone** your fork: `git clone https://github.com/ziuus/atlantis-win.git`
3. **Create a branch**: `git checkout -b feature/your-feature-name`
4. **Make changes** and test
5. **Commit**: `git commit -m "feat: add your feature"`
6. **Push**: `git push origin feature/your-feature-name`
7. **Open a Pull Request**

## Development Setup

### Prerequisites

- **Windows 10/11** with Rust installed (`rustup` recommended)
- Visual Studio Build Tools or full Visual Studio (for MSVC toolchain)
- PowerShell 7+ recommended

```powershell
# Install Rust if not present
winget install Rustlang.Rust

# Or via rustup
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Build

```powershell
git clone https://github.com/ziuus/atlantis-win.git
cd atlantis-win

# Build release
cargo build --release

# Run
cargo run --release
```

## Code Style

We follow the official Rust style guide. Run `cargo fmt --all` before committing.

### Commit Messages

We use [Conventional Commits](https://www.conventionalcommits.org/):

```bash
feat:     # New feature
fix:      # Bug fix
docs:     # Documentation only
style:    # Code style (formatting, no logic change)
refactor: # Code change that neither fixes a bug nor adds a feature
perf:     # Performance improvement
test:     # Adding or updating tests
chore:    # Maintenance
```

## Pull Request Process

### Before Submitting

- [ ] Code compiles without warnings (`cargo build --release`)
- [ ] All tests pass (`cargo test`)
- [ ] Clippy has zero warnings (`cargo clippy -- -D warnings`)
- [ ] Code is formatted (`cargo fmt --all`)
- [ ] Documentation is updated

## Code of Conduct

### Our Standards

**Positive behavior:** Being respectful, inclusive, accepting constructive criticism, focusing on what's best for the community, showing empathy.

**Unacceptable behavior:** Harassment, discriminatory language, trolling, insulting comments, public/private harassment, publishing private information, unprofessional conduct.

### Enforcement

Report violations via [GitHub Issues](https://github.com/ziuus/atlantis-win/issues).

## Getting Help

- 💬 [GitHub Discussions](https://github.com/ziuus/atlantis-win/discussions)
- 🐛 [Issue Tracker](https://github.com/ziuus/atlantis-win/issues)

---

Thank you for contributing to Atlantis Windows! 🔱
