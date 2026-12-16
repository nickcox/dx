#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

fmt() { cargo fmt --check; }
clippy() { cargo clippy --all-targets --all-features --locked -- -D warnings; }
test_core() { DX_REQUIRE_EXTERNAL_TOOLS=1 cargo test --locked; }
build() { cargo build --locked; }

smoke() (
    local shell=$1 dx="${CARGO_TARGET_DIR:-target}/debug/dx"
    echo "Checking $shell hook"
    # Exercise z and cdf even when zoxide is not installed.
    export DX_FRECENCY=1
    # Check generation separately so a failed init cannot pass as an empty hook.
    local hook
    if [[ $shell == bash ]]; then
        mkdir -p target
        local warnings
        warnings=$(mktemp target/bash-warnings.XXXXXX)
        trap 'rm -f "$warnings"' EXIT
        hook=$("$dx" init bash --menu --command-not-found 2>"$warnings") || {
            cat "$warnings" >&2
            exit 1
        }
        grep -F 'warning: ignoring --command-not-found' "$warnings" || {
            echo 'Missing Bash --command-not-found warning' >&2
            exit 1
        }
    else
        hook=$("$dx" init "$shell" --menu --command-not-found)
    fi

    case "$shell" in
        bash)
            bash --noprofile --norc -ec '
                unset -f command_not_found_handle
                eval "$1"
                if declare -F command_not_found_handle; then exit 1; fi
                cd . >/dev/null
                for name in up back forward cdf z cdr; do command -v "$name" >/dev/null; done
            ' bash "$hook"
            bash --noprofile --norc -ec '
                command_not_found_handle() { echo original; }
                before=$(declare -f command_not_found_handle)
                eval "$1"
                [[ $(declare -f command_not_found_handle) == "$before" ]]
            ' bash "$hook"
            ;;
        zsh)
            zsh -fc '
                function compdef() { :; }
                eval "$1" && cd . >/dev/null || exit 1
                for name in up back forward cdf z cdr command_not_found_handler; do
                    whence -w "$name" >/dev/null || exit 1
                done
            ' zsh "$hook"
            ;;
        fish)
            fish --no-config -c '
                source; or exit 1
                cd . >/dev/null; or exit 1
                functions -q up back forward cdf z cdr fish_command_not_found
            ' <<<"$hook"
            ;;
        pwsh)
            pwsh -NoProfile -Command "
                \$ErrorActionPreference = 'Stop'
                Invoke-Expression ([Console]::In.ReadToEnd())
                Set-Location .
                Get-Command up,back,forward,cdf,z,cdr -CommandType Alias | Out-Null
            " <<<"$hook"
            ;;
        *) echo "Unknown shell: $shell" >&2; exit 2 ;;
    esac
)

case "$#:${1:-}" in
    0:)
        shells=(bash zsh fish pwsh)
        for shell in "${shells[@]}"; do
            command -v "$shell" >/dev/null || { echo "Missing shell: $shell" >&2; exit 1; }
        done
        fmt
        clippy
        test_core
        build
        for shell in "${shells[@]}"; do smoke "$shell"; done
        ;;
    1:fmt) fmt ;;
    1:clippy) clippy ;;
    1:test) test_core ;;
    1:build) build ;;
    2:smoke) smoke "$2" ;;
    *) echo 'Usage: bash scripts/verify.sh [fmt|clippy|test|build|smoke SHELL]' >&2; exit 2 ;;
esac
