if not set -q DX_SESSION
  set -gx DX_SESSION $fish_pid
end

function __dx_is_path_like --argument __dx_cmd
  if string match -rq -- '.*/|^\.|^~|^\.{3,}$|.*-|.*_|.*\.\..*' "$__dx_cmd"
    return 0
  end
  return 1
end

function __dx_push_pwd --argument dir
  if type -q dx
    if not set -q argv[1]
      set dir "$PWD"
    end
    dx stack push "$dir" >/dev/null 2>/dev/null
  end
end

function __dx_stack_run
  if not type -q dx
    return 127
  end

  set -l __dx_origin "$PWD"
  builtin cd "$HOME" >/dev/null 2>/dev/null; or builtin cd /tmp >/dev/null 2>/dev/null
  or return 1
  dx $argv
  set -l __dx_status $status
  builtin cd "$__dx_origin" >/dev/null 2>/dev/null
  return $__dx_status
end

function __dx_cd_native
  builtin cd $argv
end

function __dx_nav_wrapper --argument mode selector
  if not type -q dx
    return 1
  end

  __dx_push_pwd

  set -l target
  set -l dx_status
  if test -n "$selector"
    set target (dx navigate $mode "$selector")
  else
    set target (dx navigate $mode)
  end
  set -l dx_status $status

  if test $dx_status -ne 0
    return $dx_status
  end
  test -n "$target"; or return 1

  __dx_cd_native "$target"
  set dx_status $status
  if test $dx_status -ne 0
    return $dx_status
  end

  __dx_push_pwd
  return 0
end

function __dx_stack_wrapper --argument op selector
  if not type -q dx
    return 1
  end

  set -l dest
  set -l origin "$PWD"
  if test -n "$selector"
    set -l target (__dx_stack_run navigate $op "$selector")
    or return 1
    test -n "$target"; or return 1
    set dest (__dx_stack_run stack $op --preview --target "$target")
    or return 1
  else
    set dest (__dx_stack_run stack $op --preview)
    or return 1
  end

  test -n "$dest"; or return 1
  __dx_cd_native "$dest"
  set -l dx_status $status
  if test $dx_status -ne 0
    return $dx_status
  end
  __dx_stack_run stack $op --target "$dest" >/dev/null
  set dx_status $status
  if test $dx_status -ne 0
    __dx_cd_native "$origin" >/dev/null 2>/dev/null
    return $dx_status
  end
  return 0
end

function __dx_jump_mode --argument mode query
  if not type -q dx
    return 1
  end

  set -l target
  set -l dx_status
  if test -n "$query"
    set -l values (dx complete $mode "$query" 2>/dev/null)
    set dx_status $status
    set target $values[1]
  else
    set -l values (dx complete $mode 2>/dev/null)
    set dx_status $status
    set target $values[1]
  end

  if test $dx_status -ne 0
    return $dx_status
  end
  test -n "$target"; or return 1

  __dx_push_pwd
  __dx_cd_native "$target"
  set dx_status $status
  if test $dx_status -ne 0
    return $dx_status
  end

  __dx_push_pwd
  return 0
end

# Fish's cd function checks operand counts and implements cd -. Save it only once.
if not functions -q __dx_fish_cd
  # An older dx hook replaced cd without saving Fish's function. Restore only
  # the embedded definition or the one installed alongside the running Fish.
  if functions cd | string match -q '*__dx_*'
    if builtin status get-file functions/cd.fish >/dev/null 2>/dev/null
      builtin status get-file functions/cd.fish | builtin source
    else
      set -l __dx_fish (builtin status fish-path)
      set -l __dx_stock_cd (builtin string replace -r '/bin/fish$' '/share/fish/functions/cd.fish' -- "$__dx_fish")
      if builtin string match -q -- '/*/bin/fish' "$__dx_fish"; and test "$__dx_stock_cd" = "$__fish_data_dir/functions/cd.fish"; and test -f "$__dx_stock_cd"
        builtin source "$__dx_stock_cd"
      end
    end
  end
  if functions cd | string match -q '*__dx_*'; or not functions -q cd
    functions -c __dx_cd_native __dx_fish_cd
  else
    functions -c cd __dx_fish_cd
  end
end

function __dx_cd_with_abbreviation
  set -l __dx_path_arg
  if test (count $argv) -eq 1
    set __dx_path_arg "$argv[1]"
  else if test (count $argv) -eq 2; and test "$argv[1]" = --
    set __dx_path_arg "$argv[2]"
  end
  if test -n "$__dx_path_arg"; and not string match -q -- '-*' "$__dx_path_arg"; and not test -d "$__dx_path_arg"; and type -q dx
    set -l __dx_resolved
    if string match -q -- '../*' "$__dx_path_arg"
      # Fish command substitutions share the caller's directory. Change to the
      # logical parent in a separate process and pass both paths as arguments.
      set -l parts (string match -r '^((?:\.\./+)+)(.*)$' -- "$__dx_path_arg")
      set __dx_resolved (/bin/sh -c 'cd -L "$1" && exec dx resolve "./$2"' sh "$PWD/$parts[2]" "$parts[3]" 2>/dev/null)
    else
      set __dx_resolved (dx resolve "$__dx_path_arg" 2>/dev/null)
    end
    if test $status -eq 0; and test -n "$__dx_resolved"
      # Native lookup also checks logical paths and CDPATH.
      __dx_fish_cd $argv 2>/dev/null; and return 0
      set argv[-1] "$__dx_resolved"
    end
  end
  __dx_fish_cd $argv
end

function cd
  set -l __dx_origin "$PWD"
  __dx_cd_with_abbreviation $argv; or return $status
  if test "$PWD" != "$__dx_origin"
    __dx_push_pwd "$__dx_origin"
    __dx_push_pwd
  end
  return 0
end

function up
  __dx_nav_wrapper up "$argv[1]"
end

function back
  __dx_stack_wrapper back "$argv[1]"
end

function forward
  __dx_stack_wrapper forward "$argv[1]"
end

function cd-
  back $argv
end

function cd+
  forward $argv
end

__DX_FISH_FRECENCY_WRAPPERS__function cdr
  __dx_jump_mode recents "$argv[1]"
end

__DX_CLAP_COMPLETION__

__DX_FISH_COMPLETION_BINDINGS__
