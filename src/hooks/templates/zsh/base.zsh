if [[ -z "${DX_SESSION:-}" ]]; then
  export DX_SESSION="$$"
fi

__dx_push_pwd() {
  command -v dx >/dev/null 2>&1 || return 0
  dx stack push "${1:-$PWD}" >/dev/null 2>&1 || true
}

__dx_stack_run() {
  (( $+commands[dx] )) || return 127

  (
    builtin cd "${HOME:-/tmp}" >/dev/null 2>&1 || builtin cd /tmp >/dev/null 2>&1 || return 1
    dx "$@"
  )
}

__dx_complete_first() {
  local __dx_target=""
  local __dx_line
  while IFS= read -r __dx_line; do
    if [[ -n "$__dx_line" ]]; then
      __dx_target="$__dx_line"
      break
    fi
  done
  printf '%s' "$__dx_target"
}

__dx_nav_wrapper() {
  local __dx_mode="$1"
  local __dx_selector="${2:-}"
  (( $+commands[dx] )) || return 1
  __dx_push_pwd

  local __dx_target=""
  if [[ -n "$__dx_selector" ]]; then
    __dx_target="$(dx navigate "$__dx_mode" "$__dx_selector")"
  else
    __dx_target="$(dx navigate "$__dx_mode")"
  fi
  local __dx_status=$?

  [[ $__dx_status -eq 0 ]] || return $__dx_status
  [[ -n "$__dx_target" ]] || return 1

  builtin cd "$__dx_target" || return $?
  __dx_push_pwd
  return 0
}

__dx_stack_wrapper() {
  local __dx_op="$1"
  local __dx_selector="${2:-}"
  (( $+commands[dx] )) || return 1
  local __dx_dest=""
  local __dx_origin="$PWD"
  if [[ -n "$__dx_selector" ]]; then
    local __dx_target
    __dx_target="$(__dx_stack_run navigate "$__dx_op" "$__dx_selector")" || return 1
    [[ -n "$__dx_target" ]] || return 1
    __dx_dest="$(__dx_stack_run stack "$__dx_op" --preview --target "$__dx_target")" || return 1
  else
    __dx_dest="$(__dx_stack_run stack "$__dx_op" --preview)" || return 1
  fi

  [[ -n "$__dx_dest" ]] || return 1
  builtin cd "$__dx_dest" || return $?
  __dx_stack_run stack "$__dx_op" --target "$__dx_dest" >/dev/null || {
    builtin cd "$__dx_origin" >/dev/null 2>&1
    return 1
  }
  return 0
}

__dx_jump_mode() {
  local __dx_mode="$1"
  local __dx_query="${2:-}"
  (( $+commands[dx] )) || return 1
  local __dx_target=""
  local __dx_output=""
  if [[ -n "$__dx_query" ]]; then
    __dx_output="$(dx complete "$__dx_mode" "$__dx_query" 2>/dev/null)"
  else
    __dx_output="$(dx complete "$__dx_mode" 2>/dev/null)"
  fi
  local __dx_status=$?
  [[ $__dx_status -eq 0 ]] || return $__dx_status
  __dx_target="$(__dx_complete_first <<< "$__dx_output")"

  [[ -n "$__dx_target" ]] || return 1

  __dx_push_pwd
  builtin cd "$__dx_target" || return $?
  __dx_push_pwd
  return 0
}

cd() {
  local __dx_origin="$PWD" __dx_path_arg="" __dx_resolved="" __dx_arg
  local __dx_mode=logical __dx_status=0 __dx_explicit_logical=0
  local -a __dx_flags=()
  for __dx_arg in "$@"; do
    case "$__dx_arg" in
      -L) __dx_explicit_logical=1; __dx_flags+=(-L) ;;
      -P) __dx_mode=physical; __dx_flags+=(-P) ;;
      --) __dx_flags+=(--); break ;;
      *) break ;;
    esac
  done

  # Leave substitutions and numeric stack references to Zsh.
  if (( $# == ${#__dx_flags[@]} + 1 )); then
    __dx_path_arg="${argv[-1]}"
  fi
  if [[ -n "$__dx_path_arg" && "$__dx_path_arg" != -* && "$__dx_path_arg" != +<-> ]] && (( $+commands[dx] )); then
    # -L overrides CHASE_LINKS, but not -P or CHASE_DOTS on parent paths.
    if [[ ( -o chaselinks && $__dx_explicit_logical == 0 ) || ( -o chasedots && "/$__dx_path_arg/" == */../* ) ]]; then
      __dx_mode=physical
    fi
    __dx_resolved="$(DX_CD_MODE="$__dx_mode" dx --hook-path resolve -- "$__dx_path_arg" 2>/dev/null)" || __dx_status=$?
    [[ $__dx_status -eq 3 ]] && return 3
  fi
  # Probe native lookup without running chpwd. Only the real change emits diagnostics.
  if [[ $__dx_status -eq 0 && -n "$__dx_resolved" ]] && ! (builtin cd -q "$@" >/dev/null 2>&1); then
    set -- "${__dx_flags[@]}" "$__dx_resolved"
  fi
  builtin cd "$@" || return $?
  if [[ "$PWD" != "$__dx_origin" ]]; then
    __dx_push_pwd "$__dx_origin"
    __dx_push_pwd
  fi
  return 0
}

__DX_POSIX_WRAPPER_DECLARATIONS__

__DX_ZSH_COMPLETION_FUNCTIONS__

__DX_CLAP_COMPLETION__

__DX_ZSH_COMPLETION_BINDINGS__
