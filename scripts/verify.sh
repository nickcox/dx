#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Do not inherit developer settings, including DX_UPDATE_GOLDENS.
for name in "${!DX_@}"; do unset "$name"; done

fmt() { cargo fmt --check; }
clippy() { cargo clippy --all-targets --all-features --locked -- -D warnings; }
test_core() { DX_REQUIRE_EXTERNAL_TOOLS=1 cargo test --locked; }
build() { cargo build --locked; }

smoke() (
    local shell=$1 bin dx sandbox
    echo "Checking $shell hook"
    # Generated hooks call dx by name, including after changing directory.
    bin=$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd -P)
    dx="$bin/dx"
    export PATH="$bin:$PATH"
    unset -f dx
    unset BASH_ENV ENV

    mkdir -p target
    sandbox=$(mktemp -d "$PWD/target/smoke.XXXXXX")
    trap 'rm -rf -- "$sandbox"' EXIT
    export HOME="$sandbox" XDG_RUNTIME_DIR="$sandbox" DX_SESSION="smoke-$shell"
    export XDG_CONFIG_HOME="$sandbox/config" XDG_DATA_HOME="$sandbox/data"
    export XDG_CACHE_HOME="$sandbox/cache" _ZO_DATA_DIR="$sandbox/zoxide"
    export DX_CONFIG="$sandbox/config.toml"
    : > "$DX_CONFIG"
    # Exercise z and cdf even when zoxide is not installed.
    export DX_FRECENCY=1
    # Check generation separately so a failed init cannot pass as an empty hook.
    local hook
    if [[ $shell == bash || $shell == zsh ]]; then
        local warnings="$sandbox/warnings"
        hook=$("$dx" init "$shell" --menu --command-not-found 2>"$warnings") || {
            cat "$warnings" >&2
            exit 1
        }
        grep -F 'warning: ignoring --command-not-found' "$warnings" || {
            echo "Missing $shell --command-not-found warning" >&2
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
                if (( $+functions[command_not_found_handler] )); then exit 1; fi
                for name in up back forward cdf z cdr; do
                    whence -w "$name" >/dev/null || exit 1
                done
            ' zsh "$hook"
            zsh -fc '
                function compdef() { :; }
                command_not_found_handler() { echo original; }
                before=$functions[command_not_found_handler]
                eval "$1" || exit 1
                [[ $functions[command_not_found_handler] == "$before" ]]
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
