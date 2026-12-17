# Developer verification

On macOS or Linux, put stable Rust (including Cargo, rustfmt and Clippy),
Bash, Zsh, Fish and PowerShell (`pwsh`) on `PATH`. From the repository root,
run this in PowerShell or a Unix shell:

```sh
bash scripts/verify.sh
```

The script checks formatting, runs Clippy and the Rust tests, builds `dx`
and smoke-tests all four shell integrations. It stops on the first failure,
including a missing shell.

CI also tests on Windows, checks the Nix flake and packages, and lints and
parses the generated hooks and checked-in goldens.
