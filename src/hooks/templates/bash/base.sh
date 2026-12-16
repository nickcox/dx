if [[ -z "${DX_SESSION:-}" ]]; then
  export DX_SESSION="$$"
fi

__dx_push_pwd() {
  command -v dx >/dev/null 2>&1 || return 0
  dx stack push "${1:-$PWD}" >/dev/null 2>&1 || true
}

__dx_stack_run() {
  command -v dx >/dev/null 2>&1 || return 127

  (
    builtin cd "${HOME:-/tmp}" >/dev/null 2>&1 || builtin cd /tmp >/dev/null 2>&1 || return 1
    dx "$@"
  )
}

__dx_cd_native() {
  builtin cd "$@"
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
  command -v dx >/dev/null 2>&1 || return 1
  __dx_push_pwd

  local __dx_target=""
  if [[ -n "$__dx_selector" ]]; then
    __dx_target="$(dx navigate "$__dx_mode" "$__dx_selector")"
  else
    __dx_target="$(dx navigate "$__dx_mode")"
  fi
  local __dx_status=$?

  [[ $__dx_status -eq 0 ]] || return "$__dx_status"
  [[ -n "$__dx_target" ]] || return 1

  __dx_cd_native "$__dx_target" || return $?
  __dx_push_pwd
  return 0
}

__dx_stack_wrapper() {
  local __dx_op="$1"
  local __dx_selector="${2:-}"
  command -v dx >/dev/null 2>&1 || return 1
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
  __dx_cd_native "$__dx_dest" || return $?
  __dx_stack_run stack "$__dx_op" --target "$__dx_dest" >/dev/null || {
    __dx_cd_native "$__dx_origin" >/dev/null 2>&1
    return 1
  }
  return 0
}

__dx_jump_mode() {
  local __dx_mode="$1"
  local __dx_query="${2:-}"
  command -v dx >/dev/null 2>&1 || return 1
  local __dx_target=""
  local __dx_output=""
  if [[ -n "$__dx_query" ]]; then
    __dx_output="$(dx complete "$__dx_mode" "$__dx_query" 2>/dev/null)"
  else
    __dx_output="$(dx complete "$__dx_mode" 2>/dev/null)"
  fi
  local __dx_status=$?
  [[ $__dx_status -eq 0 ]] || return "$__dx_status"
  __dx_target="$(__dx_complete_first <<< "$__dx_output")"

  [[ -n "$__dx_target" ]] || return 1

  __dx_push_pwd
  __dx_cd_native "$__dx_target" || return $?
  __dx_push_pwd
  return 0
}

# Run in a command substitution so the shell can apply its own -L/-P rules
# to leading parent components without changing directory in the calling shell.
__dx_resolve_cd() {
  local __dx_query="$1"
  shift
  if [[ "$__dx_query" == ../* ]]; then
    while [[ "$__dx_query" == ../* ]]; do
      builtin cd "$@" .. >/dev/null || return 1
      __dx_query="${__dx_query#../}"
      while [[ "$__dx_query" == /* ]]; do
        __dx_query="${__dx_query#/}"
      done
    done
    __dx_query="./$__dx_query"
  fi
  dx resolve "$__dx_query"
}

cd() {
  local __dx_origin="$PWD" __dx_path_arg="" __dx_resolved __dx_arg
  local -a __dx_flags=()
  for __dx_arg in "$@"; do
    case "$__dx_arg" in
      -L|-P) __dx_flags+=("$__dx_arg") ;;
      --) __dx_flags+=(--); break ;;
      *) break ;;
    esac
  done

  # Only expand a single missing path. Bash handles symlinks and extra operands.
  if (( $# == ${#__dx_flags[@]} + 1 )); then
    __dx_path_arg="${!#}"
  fi
  if [[ -n "$__dx_path_arg" && "$__dx_path_arg" != -* && ! -d "$__dx_path_arg" ]] &&
     command -v dx >/dev/null 2>&1 &&
     __dx_resolved="$(__dx_resolve_cd "$__dx_path_arg" "${__dx_flags[@]}" 2>/dev/null)" && [[ -n "$__dx_resolved" ]]; then
    # Native lookup also checks logical paths, CDPATH and cdable_vars.
    if ! __dx_cd_native "$@" 2>/dev/null; then
      __dx_cd_native "${__dx_flags[@]}" "$__dx_resolved" || return $?
    fi
  else
    __dx_cd_native "$@" || return $?
  fi
  if [[ "$PWD" != "$__dx_origin" ]]; then
    __dx_push_pwd "$__dx_origin"
    __dx_push_pwd
  fi
  return 0
}

__DX_POSIX_WRAPPER_DECLARATIONS__

__DX_BASH_COMPLETION_FUNCTIONS__

__DX_CLAP_COMPLETION__

__DX_BASH_COMPLETION_BINDINGS__
