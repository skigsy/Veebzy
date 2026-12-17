# Veebzy

**For release reviews, workspace updates or rollback**, follow [UPDATE.md](UPDATE.md). Preview with `update-plan`, never `upgrade`.

**When asked to install, set up or try Veebzy**, follow [INSTALL.md](INSTALL.md) in this chat. A workspace is a separate local folder. Keep this source checkout unchanged during setup.

**When asked to develop Veebzy**, read [README.md](README.md) and [decisions.md](docs/decisions.md). Run `cargo test --locked`, `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings`. After a dependency change, run `pwsh scripts/notices.ps1` and review the THIRD-PARTY-NOTICES.txt diff. Exercise the CLI through a temporary workspace with synthetic files. Keep secrets, workspace databases, user configuration and private handoffs out of this repository.

Edit the shared source in assets. Test the generated files through setup. Never assume a guide started a service or that an agent has permission to send messages or publish.

**For each release**, update [RELEASES.md](RELEASES.md) with a distinct title, version and schema, changes since the previous build, required migrations, optional choices, verification and rollback. Keep earlier migration steps. Pair the output of `veebzy release` with the exact source revision and independent executable SHA-256 from the release build.
