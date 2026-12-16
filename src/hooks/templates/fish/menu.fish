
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
__DX_FISH_MENU_MAPPING_CASES__
    case __DX_FISH_MENU_CASE_WORDS__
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
