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

function cdf
  __dx_jump_mode frecents "$argv[1]"
end

function z
  cdf $argv
end

function cdr
  __dx_jump_mode recents "$argv[1]"
end

# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_dx_global_optspecs
    string join \n h/help V/version
end

function __fish_dx_needs_command
    # Figure out if the current invocation already has a command.
    set -l cmd (commandline -opc)
    set -e cmd[1]
    argparse -s (__fish_dx_global_optspecs) -- $cmd 2>/dev/null
    or return
    if set -q argv[1]
        # Also print the command, so this can be used to figure out what it is.
        echo $argv[1]
        return 1
    end
    return 0
end

function __fish_dx_using_subcommand
    set -l cmd (__fish_dx_needs_command)
    test -z "$cmd"
    and return 1
    contains -- $cmd[1] $argv
end

complete -c dx -n "__fish_dx_needs_command" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_needs_command" -s V -l version -d 'Print version'
complete -c dx -n "__fish_dx_needs_command" -f -a "resolve"
complete -c dx -n "__fish_dx_needs_command" -f -a "init"
complete -c dx -n "__fish_dx_needs_command" -f -a "complete"
complete -c dx -n "__fish_dx_needs_command" -f -a "navigate"
complete -c dx -n "__fish_dx_needs_command" -f -a "bookmarks"
complete -c dx -n "__fish_dx_needs_command" -f -a "stack"
complete -c dx -n "__fish_dx_needs_command" -f -a "menu"
complete -c dx -n "__fish_dx_needs_command" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c dx -n "__fish_dx_using_subcommand resolve" -l list
complete -c dx -n "__fish_dx_using_subcommand resolve" -l json
complete -c dx -n "__fish_dx_using_subcommand resolve" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand init" -l command-not-found
complete -c dx -n "__fish_dx_using_subcommand init" -l menu
complete -c dx -n "__fish_dx_using_subcommand init" -l native-menu
complete -c dx -n "__fish_dx_using_subcommand init" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand complete; and not __fish_seen_subcommand_from paths ancestors frecents recents stack filesystem help" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand complete; and not __fish_seen_subcommand_from paths ancestors frecents recents stack filesystem help" -f -a "paths"
complete -c dx -n "__fish_dx_using_subcommand complete; and not __fish_seen_subcommand_from paths ancestors frecents recents stack filesystem help" -f -a "ancestors"
complete -c dx -n "__fish_dx_using_subcommand complete; and not __fish_seen_subcommand_from paths ancestors frecents recents stack filesystem help" -f -a "frecents"
complete -c dx -n "__fish_dx_using_subcommand complete; and not __fish_seen_subcommand_from paths ancestors frecents recents stack filesystem help" -f -a "recents"
complete -c dx -n "__fish_dx_using_subcommand complete; and not __fish_seen_subcommand_from paths ancestors frecents recents stack filesystem help" -f -a "stack"
complete -c dx -n "__fish_dx_using_subcommand complete; and not __fish_seen_subcommand_from paths ancestors frecents recents stack filesystem help" -f -a "filesystem"
complete -c dx -n "__fish_dx_using_subcommand complete; and not __fish_seen_subcommand_from paths ancestors frecents recents stack filesystem help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from paths" -l limit -r
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from paths" -l json
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from paths" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from ancestors" -l limit -r
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from ancestors" -l json
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from ancestors" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from frecents" -l limit -r
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from frecents" -l json
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from frecents" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from recents" -l session -r
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from recents" -l limit -r
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from recents" -l json
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from recents" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from stack" -l direction -r -f -a "back\t''
forward\t''"
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from stack" -l session -r
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from stack" -l limit -r
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from stack" -l json
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from stack" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from filesystem" -l limit -r
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from filesystem" -l json
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from filesystem" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from help" -f -a "paths"
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from help" -f -a "ancestors"
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from help" -f -a "frecents"
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from help" -f -a "recents"
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from help" -f -a "stack"
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from help" -f -a "filesystem"
complete -c dx -n "__fish_dx_using_subcommand complete; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c dx -n "__fish_dx_using_subcommand navigate" -l session -r
complete -c dx -n "__fish_dx_using_subcommand navigate" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and not __fish_seen_subcommand_from add remove list prune help" -l json -d 'Output as JSON'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and not __fish_seen_subcommand_from add remove list prune help" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and not __fish_seen_subcommand_from add remove list prune help" -f -a "add" -d 'Save a bookmark for a directory'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and not __fish_seen_subcommand_from add remove list prune help" -f -a "remove" -d 'Remove a saved bookmark'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and not __fish_seen_subcommand_from add remove list prune help" -f -a "list" -d 'List saved bookmarks (default when no subcommand given)'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and not __fish_seen_subcommand_from add remove list prune help" -f -a "prune" -d 'Remove bookmarks whose target directory no longer exists'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and not __fish_seen_subcommand_from add remove list prune help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from add" -l json -d 'Output as JSON'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from add" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from remove" -l json -d 'Output as JSON'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from remove" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from list" -l json -d 'Output as JSON'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from list" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from prune" -l json -d 'Output as JSON'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from prune" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from help" -f -a "add" -d 'Save a bookmark for a directory'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from help" -f -a "remove" -d 'Remove a saved bookmark'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from help" -f -a "list" -d 'List saved bookmarks (default when no subcommand given)'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from help" -f -a "prune" -d 'Remove bookmarks whose target directory no longer exists'
complete -c dx -n "__fish_dx_using_subcommand bookmarks; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -l direction -r -f -a "back\t''
forward\t''
both\t''"
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -l session -r
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -l list
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -l clear
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -l json
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -f -a "push"
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -f -a "back" -d 'Step back through the session\'s history, the way `back` does'
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -f -a "forward" -d 'Step forward again, the way `forward` does'
complete -c dx -n "__fish_dx_using_subcommand stack; and not __fish_seen_subcommand_from push back forward help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from push" -l session -r
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from push" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from back" -l session -r
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from back" -l target -r
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from back" -l preview -d 'Print the destination without changing session history'
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from back" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from forward" -l session -r
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from forward" -l target -r
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from forward" -l preview -d 'Print the destination without changing session history'
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from forward" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from help" -f -a "push"
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from help" -f -a "back" -d 'Step back through the session\'s history, the way `back` does'
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from help" -f -a "forward" -d 'Step forward again, the way `forward` does'
complete -c dx -n "__fish_dx_using_subcommand stack; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c dx -n "__fish_dx_using_subcommand menu" -l buffer -d 'Full command-line buffer text' -r
complete -c dx -n "__fish_dx_using_subcommand menu" -l cursor -d 'Cursor byte position within the buffer' -r
complete -c dx -n "__fish_dx_using_subcommand menu" -l cwd -d 'Working directory (defaults to current directory)' -r -f -a "(__fish_complete_directories)"
complete -c dx -n "__fish_dx_using_subcommand menu" -l session -d 'Session identifier (defaults to DX_SESSION env var)' -r
complete -c dx -n "__fish_dx_using_subcommand menu" -l prompt-row -d 'Prompt row override for shells that can provide buffer cursor row' -r
complete -c dx -n "__fish_dx_using_subcommand menu" -l mode -d 'Explicit mapped-command menu mode for init-generated external command hooks' -r -f -a "path\t''
directory\t''
file\t''"
complete -c dx -n "__fish_dx_using_subcommand menu" -l shell -d 'Shell syntax used for replacement text' -r -f -a "bash\t''
zsh\t''
fish\t''
pwsh\t''"
complete -c dx -n "__fish_dx_using_subcommand menu" -s h -l help -d 'Print help'
complete -c dx -n "__fish_dx_using_subcommand help; and not __fish_seen_subcommand_from resolve init complete navigate bookmarks stack menu help" -f -a "resolve"
complete -c dx -n "__fish_dx_using_subcommand help; and not __fish_seen_subcommand_from resolve init complete navigate bookmarks stack menu help" -f -a "init"
complete -c dx -n "__fish_dx_using_subcommand help; and not __fish_seen_subcommand_from resolve init complete navigate bookmarks stack menu help" -f -a "complete"
complete -c dx -n "__fish_dx_using_subcommand help; and not __fish_seen_subcommand_from resolve init complete navigate bookmarks stack menu help" -f -a "navigate"
complete -c dx -n "__fish_dx_using_subcommand help; and not __fish_seen_subcommand_from resolve init complete navigate bookmarks stack menu help" -f -a "bookmarks"
complete -c dx -n "__fish_dx_using_subcommand help; and not __fish_seen_subcommand_from resolve init complete navigate bookmarks stack menu help" -f -a "stack"
complete -c dx -n "__fish_dx_using_subcommand help; and not __fish_seen_subcommand_from resolve init complete navigate bookmarks stack menu help" -f -a "menu"
complete -c dx -n "__fish_dx_using_subcommand help; and not __fish_seen_subcommand_from resolve init complete navigate bookmarks stack menu help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from complete" -f -a "paths"
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from complete" -f -a "ancestors"
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from complete" -f -a "frecents"
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from complete" -f -a "recents"
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from complete" -f -a "stack"
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from complete" -f -a "filesystem"
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from bookmarks" -f -a "add" -d 'Save a bookmark for a directory'
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from bookmarks" -f -a "remove" -d 'Remove a saved bookmark'
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from bookmarks" -f -a "list" -d 'List saved bookmarks (default when no subcommand given)'
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from bookmarks" -f -a "prune" -d 'Remove bookmarks whose target directory no longer exists'
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from stack" -f -a "push"
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from stack" -f -a "back" -d 'Step back through the session\'s history, the way `back` does'
complete -c dx -n "__fish_dx_using_subcommand help; and __fish_seen_subcommand_from stack" -f -a "forward" -d 'Step forward again, the way `forward` does'


complete -c cd -a '(dx complete paths (commandline -ct) 2>/dev/null)'
complete -c up -a '(dx complete ancestors (commandline -ct) 2>/dev/null)'
complete -c cdf -a '(dx complete frecents (commandline -ct) 2>/dev/null)'
complete -c z -a '(dx complete frecents (commandline -ct) 2>/dev/null)'
complete -c cdr -a '(dx complete recents (commandline -ct) 2>/dev/null)'
complete -c back -a '(dx complete stack --direction back (commandline -ct) 2>/dev/null)'
complete -c cd- -a '(dx complete stack --direction back (commandline -ct) 2>/dev/null)'
complete -c forward -a '(dx complete stack --direction forward (commandline -ct) 2>/dev/null)'
complete -c cd+ -a '(dx complete stack --direction forward (commandline -ct) 2>/dev/null)'

function __dx_menu_complete
  if test "$DX_MENU" = "0"; or not type -q dx
    commandline -f complete
    return
  end

  # Fish splits command substitutions at newlines. Never rejoin editor lines.
  set -l buf (commandline)
  if test (count $buf) -ne 1
    commandline -f complete
    return
  end
  set -l char_cursor (commandline -C)
  set -l cur_prefix (string sub -l $char_cursor -- "$buf")
  # dx takes a byte cursor but returns Fish replacement offsets in characters.
  set -l cur (printf '%s' "$cur_prefix" | command wc -c | string trim)
  set -l first (string split ' ' -- "$buf")[1]
  set -l dx_menu_mode

  switch "$first"

    case cd up cdf z cdr back forward 'cd-' 'cd+'
      # dx navigation command – try menu
    case '*'
      commandline -f complete
      return
  end

  set -l mode_args
  if test -n "$dx_menu_mode"
    set mode_args --mode "$dx_menu_mode"
  end
  set -l json (dx menu --shell fish $mode_args --buffer "$buf" --cursor $cur --cwd "$PWD" --session "$DX_SESSION" </dev/tty 2>/dev/tty)
  if test $status -ne 0; or test (count $json) -ne 1
    commandline -f complete
    return
  end

  # Accept only the compact field order emitted by MenuAction::to_json.
  set -l geometry '(?:,"redrawRow":[0-9]+,"scrollRows":[0-9]+)?'
  if string match -rq '^\{"action":"cancel"(?:,"terminal":"dirty")?'$geometry'\}$' -- "$json"
    commandline -C (string length -- "$buf")
    commandline -f repaint
    return
  end

  # Limit offsets before doing arithmetic. Paths contain no control characters,
  # so the only JSON escapes dx emits here are for quotes and backslashes.
  set -l offset '(0|[1-9][0-9]{0,8})'
  set -l path '((?:[^"\x5c[:cntrl:]]|\x5c["\x5c])+)'
  set -l pattern '^\{"action":"replace","replaceStart":'$offset',"replaceEnd":'$offset',"value":"'$path'","terminal":"(clean|dirty)"'$geometry'\}$'
  set -l fields (string match -r -- "$pattern" "$json")
  if test (count $fields) -ne 5
    commandline -f complete
    return
  end
  set -l rs $fields[2]
  set -l re $fields[3]
  if test $re -lt $rs; or test $re -ne $char_cursor
    commandline -f complete
    return
  end

  # Decode once so a literal backslash cannot escape the next decoded character.
  set -l value (string replace -ra '\x5c(["\x5c])' '$1' -- "$fields[4]")
  set -l terminal $fields[5]
  set -l prefix (string sub -l $rs -- "$buf")
  set -l suffix (string sub -s (math $re + 1) -- "$buf")
  commandline -r -- "$prefix$value$suffix"
  commandline -C (math $rs + (string length -- "$value"))
  if test "$terminal" = "dirty"
    commandline -f repaint
  end
end

bind \t __dx_menu_complete

function fish_command_not_found --argument __dx_cmd
  if set -q DX_RESOLVE_GUARD
    printf '%s: command not found\n' "$__dx_cmd" >&2
    return 127
  end

  if not __dx_is_path_like "$__dx_cmd"
    printf '%s: command not found\n' "$__dx_cmd" >&2
    return 127
  end

  if not type -q dx
    printf '%s: command not found\n' "$__dx_cmd" >&2
    return 127
  end

  set -lx DX_RESOLVE_GUARD 1
  set -l __dx_resolved (dx resolve "$__dx_cmd" 2>/dev/null)
  set -l __dx_resolve_status $status
  set -e DX_RESOLVE_GUARD

  if test $__dx_resolve_status -ne 0; or test -z "$__dx_resolved"
    printf '%s: command not found\n' "$__dx_cmd" >&2
    return 127
  end

  __dx_cd_native "$__dx_resolved"
  set -l __dx_cd_status $status
  if test $__dx_cd_status -ne 0
    return $__dx_cd_status
  end

  __dx_push_pwd
  return 0
end
