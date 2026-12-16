if [[ -z "${DX_SESSION:-}" ]]; then
  export DX_SESSION="$$"
fi

__dx_record_visit() {
  command -v dx >/dev/null 2>&1 || return 0
  # Native lookup may have entered a different path. Check it before either push.
  if [[ "$PWD" != "$2" ]]; then
    dx --hook-path resolve -- "$PWD" >/dev/null 2>&1 || return 0
  fi
  dx --hook-path stack push -- "$1" >/dev/null 2>&1 || return 0
  dx --hook-path stack push -- "$PWD" >/dev/null 2>&1 || true
}

__dx_stack_run() {
  command -v dx >/dev/null 2>&1 || return 127

  (
    builtin cd "${HOME:-/tmp}" >/dev/null 2>&1 || builtin cd /tmp >/dev/null 2>&1 || return 1
    dx --hook-path "$@"
  )
}

# A missing dx destination must not be corrected to a different directory.
__dx_cd_exact() {
  local __dx_status=0 __dx_spell=0
  if shopt -q cdspell; then
    __dx_spell=1
    shopt -u cdspell
  fi
  builtin cd "$@" || __dx_status=$?
  if (( __dx_spell )); then
    shopt -s cdspell
  fi
  return "$__dx_status"
}

__dx_visit() {
  local __dx_origin="$PWD"
  [[ -n "$1" ]] || return 1
  __dx_cd_exact "$1" || return $?
  __dx_record_visit "$__dx_origin" "$1"
}

__dx_nav_wrapper() {
  local __dx_mode="$1"
  local __dx_selector="${2:-}"
  command -v dx >/dev/null 2>&1 || return 1
  local __dx_target
  if [[ -n "$__dx_selector" ]]; then
    __dx_target="$(dx --hook-path navigate "$__dx_mode" -- "$__dx_selector")" || return $?
  else
    __dx_target="$(dx --hook-path navigate "$__dx_mode")" || return $?
  fi
  __dx_visit "$__dx_target"
}

__dx_stack_wrapper() {
  local __dx_op="$1"
  local __dx_selector="${2:-}"
  command -v dx >/dev/null 2>&1 || return 1
  local __dx_dest=""
  local __dx_origin="$PWD"
  if [[ -n "$__dx_selector" ]]; then
    local __dx_target
    __dx_target="$(__dx_stack_run navigate "$__dx_op" -- "$__dx_selector")" || return $?
    [[ -n "$__dx_target" ]] || return 1
    __dx_dest="$(__dx_stack_run stack "$__dx_op" --preview --target "$__dx_target")" || return $?
  else
    __dx_dest="$(__dx_stack_run stack "$__dx_op" --preview)" || return $?
  fi

  [[ -n "$__dx_dest" ]] || return 1
  __dx_cd_exact "$__dx_dest" || return $?
  __dx_stack_run stack "$__dx_op" --target "$__dx_dest" >/dev/null || {
    local __dx_status=$?
    __dx_cd_exact "$__dx_origin" >/dev/null 2>&1 || true
    return "$__dx_status"
  }
  return 0
}

__dx_jump_mode() {
  local __dx_mode="$1"
  local __dx_query="${2:-}"
  command -v dx >/dev/null 2>&1 || return 1
  local __dx_target
  if [[ -n "$__dx_query" ]]; then
    __dx_target="$(dx --hook-path complete "$__dx_mode" -- "$__dx_query" 2>/dev/null)" || return $?
  else
    __dx_target="$(dx --hook-path complete "$__dx_mode" 2>/dev/null)" || return $?
  fi
  __dx_visit "$__dx_target"
}

cd() {
  local __dx_origin="$PWD" __dx_path_arg="" __dx_resolved="" __dx_arg
  local __dx_mode=logical __dx_status=0
  [[ -o physical ]] && __dx_mode=physical
  local -a __dx_flags=()
  for __dx_arg in "$@"; do
    case "$__dx_arg" in
      -L) __dx_mode=logical; __dx_flags+=(-L) ;;
      -P) __dx_mode=physical; __dx_flags+=(-P) ;;
      --) __dx_flags+=(--); break ;;
      *) break ;;
    esac
  done

  # Only a single path operand can be abbreviated.
  if (( $# == ${#__dx_flags[@]} + 1 )); then
    __dx_path_arg="${!#}"
  fi
  if [[ -n "$__dx_path_arg" && "$__dx_path_arg" != -* ]] && command -v dx >/dev/null 2>&1; then
    __dx_resolved="$(DX_CD_MODE="$__dx_mode" dx --hook-path resolve -- "$__dx_path_arg" 2>/dev/null)" || __dx_status=$?
    [[ $__dx_status -eq 3 ]] && return 3
  fi
  if [[ $__dx_status -eq 0 && -n "$__dx_resolved" ]]; then
    # Native lookup also checks logical paths, CDPATH and cdable_vars.
    if ! builtin cd "$@" 2>/dev/null; then
      # Bash 3.2 treats an empty array as unset under nounset.
      __dx_flags+=("$__dx_resolved")
      __dx_cd_exact "${__dx_flags[@]}" || return $?
    fi
  else
    builtin cd "$@" || return $?
  fi
  if [[ "$PWD" != "$__dx_origin" ]]; then
    __dx_record_visit "$__dx_origin" "$__dx_resolved"
  fi
  return 0
}

__DX_POSIX_WRAPPER_DECLARATIONS__

__DX_BASH_COMPLETION_FUNCTIONS__

__DX_CLAP_COMPLETION__

__DX_BASH_COMPLETION_BINDINGS__
