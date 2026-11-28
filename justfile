build-install:
    cargo install --path cli


test:
    cargo test --workspace


test-server-off:
    TSK_DOLT_SERVER=off cargo test --workspace


build:
    cargo build --workspace


uninstall:
    cargo uninstall tsk-bin


bump VERSION:
    python3 ops/local/bump-version.py {{VERSION}}


release:
    bash ops/local/release.sh


publish:
    cargo publish --package tsk-bin


ledger-fetch:
    @tsk ledger fetch


ledger-push MESSAGE:
    tsk ledger push "{{MESSAGE}}"
